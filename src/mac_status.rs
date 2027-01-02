use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use image::ImageEncoder;
use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAnimationContext, NSApplication, NSButton, NSCellImagePosition, NSColor, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventType, NSFont, NSImage, NSImageScaling, NSMenu,
    NSMenuItem, NSPopover, NSPopoverBehavior, NSSlider, NSStatusBar, NSStatusItem, NSTextField,
    NSTrackingArea, NSTrackingAreaOptions, NSView, NSViewController, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSData, NSObject, NSPoint, NSRect, NSRectEdge, NSSize, NSString,
};

use fastframe_tray::{Config, DrawIcon, Event, IconColour, MenuItem};

thread_local! {
    static CONTROLLER: RefCell<Option<Controller>> = const { RefCell::new(None) };
}
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct Bridge {
    id: u64,
    ids: Vec<Option<&'static str>>,
    events: Mutex<VecDeque<Event>>,
    shown: AtomicBool,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Bridge {
    fn choose(&self, tag: isize) {
        if let Ok(index) = usize::try_from(tag)
            && let Some(Some(id)) = self.ids.get(index)
        {
            self.push(Event::Menu(id));
        }
    }

    fn push(&self, event: Event) {
        if let Ok(mut events) = self.events.lock() {
            events.push_back(event);
        }
        (self.wake)();
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustiSpotMenuBarActions"]
    #[ivars = Arc<Bridge>]
    struct MenuBarActions;

    impl MenuBarActions {
        #[unsafe(method(choose:))]
        fn choose(&self, sender: &NSObject) {
            let tag: isize = unsafe { msg_send![sender, tag] };
            self.ivars().choose(tag);
        }

        #[unsafe(method(seek:))]
        fn seek(&self, slider:&NSSlider) {
            let Some(mtm) = MainThreadMarker::new() else { return; };
            let dragging = NSApplication::sharedApplication(mtm).currentEvent().is_some_and(|event| {
                matches!(event.r#type(), NSEventType::LeftMouseDown | NSEventType::LeftMouseDragged)
            });
            with_controller(self.ivars().id, |controller, _| {
                controller.player.slide(slider.doubleValue().round() as u32, dragging);
            });
            if !dragging {
                (self.ivars().wake)();
            }
        }

        #[unsafe(method(toggle:))]
        fn toggle(&self, _sender: &NSObject) {
            let Some(mtm) = MainThreadMarker::new() else { return; };
            let context = NSApplication::sharedApplication(mtm).currentEvent().is_some_and(|event| {
                event.r#type() == NSEventType::RightMouseUp
                    || event.modifierFlags().contains(NSEventModifierFlags::Control)
            });
            popup(self.ivars().id, context);
        }

    }
);

impl MenuBarActions {
    fn new(mtm: MainThreadMarker, bridge: Arc<Bridge>) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(bridge);
        unsafe { msg_send![super(this), init] }
    }
}

fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn rounded(view: &NSView, radius: f64) {
    view.setWantsLayer(true);
    unsafe {
        let layer: Retained<NSObject> = msg_send![view, layer];
        let _: () = msg_send![&*layer,setCornerRadius:radius];
        let _: () = msg_send![&*layer,setMasksToBounds:true];
    }
}

fn caption(view: &NSView, rect: NSRect, size: f64, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&NSString::new(), mtm);
    field.setFrame(rect);
    field.setFont(Some(&NSFont::systemFontOfSize(size)));
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    field.setMaximumNumberOfLines(1);
    // NSLineBreakByTruncatingTail
    unsafe {
        let _: () = msg_send![&*field,setLineBreakMode:4usize];
    }
    view.addSubview(&field);
    field
}

fn bar(
    view: &NSView,
    rect: NSRect,
    color: &NSColor,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let line = caption(view, rect, 10., mtm);
    line.setBackgroundColor(Some(color));
    line.setDrawsBackground(true);
    rounded(&line, rect.size.height / 2.);
    line
}

// Keep the hit area fixed while the highlight fades behind the symbol.
define_class!(
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[name = "RustiSpotTransportButton"]
    #[ivars = Retained<NSTextField>]
    struct TransportButton;
    impl TransportButton {
        #[unsafe(method(mouseEntered:))]
        fn entered(&self,_event:&NSEvent){self.highlight_hover(self.isEnabled());}
        #[unsafe(method(mouseExited:))]
        fn exited(&self,_event:&NSEvent){self.highlight_hover(false);}
    }
);

impl TransportButton {
    fn highlight_hover(&self, on: bool) {
        let alpha = if on { 0.45f64 } else { 0.0 };
        if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
            self.ivars().setAlphaValue(alpha);
            return;
        }
        NSAnimationContext::beginGrouping();
        NSAnimationContext::currentContext().setDuration(if on { 0.12 } else { 0.18 });
        unsafe {
            let animator: Retained<NSObject> = msg_send![&**self.ivars(), animator];
            let _: () = msg_send![&*animator,setAlphaValue:alpha];
        }
        NSAnimationContext::endGrouping();
    }
}

fn player_button(
    view: &NSView,
    rect: NSRect,
    actions: &MenuBarActions,
    mtm: MainThreadMarker,
) -> Retained<NSButton> {
    let background = bar(view, rect, &NSColor::tertiaryLabelColor(), mtm);
    rounded(&background, rect.size.height / 2.);
    background.setAlphaValue(0.);
    // Decoration only: an empty label would be a silent VoiceOver stop.
    unsafe {
        let cell: Option<Retained<NSObject>> = msg_send![&*background, cell];
        if let Some(cell) = cell {
            let _: () = msg_send![&*cell,setAccessibilityElement:false];
        }
        let _: () = msg_send![&*background,setAccessibilityElement:false];
    }
    let button: Retained<TransportButton> = unsafe {
        let this = mtm.alloc::<TransportButton>().set_ivars(background);
        msg_send![super(this),initWithFrame:rect]
    };
    unsafe {
        button.setTarget(Some(actions));
        button.setAction(Some(sel!(choose:)));
        let area = NSTrackingArea::initWithRect_options_owner_userInfo(
            mtm.alloc(),
            NSRect::ZERO,
            NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect,
            Some(&button),
            None,
        );
        button.addTrackingArea(&area);
    }
    view.addSubview(&button);
    button.into_super()
}

// NSGlassEffectView appeared in macOS 26. The interactive effect is newer
// still. Keep the same controls and hit targets on earlier systems.
fn transport(view: &NSView, mtm: MainThreadMarker) -> Retained<NSView> {
    let rect = frame(68., 47., 196., 48.);
    let content = NSView::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::ZERO, rect.size));
    if let Some(class) = objc2::runtime::AnyClass::get(c"NSGlassEffectView") {
        unsafe {
            let allocation: objc2::rc::Allocated<NSView> = msg_send![class, alloc];
            let glass: Retained<NSView> = msg_send![allocation,initWithFrame:rect];
            let _: () = msg_send![&*glass,setCornerRadius:24.0f64];
            let _: () = msg_send![&*glass,setContentView:&*content];
            let interactive: bool =
                msg_send![&*glass,respondsToSelector:sel!(setEffectIsInteractive:)];
            if interactive {
                let _: () = msg_send![&*glass,setEffectIsInteractive:true];
            }
            view.addSubview(&glass);
        }
    } else {
        content.setFrame(rect);
        view.addSubview(&content);
    }
    content
}

fn glyph(id: &str, text: &str) -> (&'static str, f64) {
    match id {
        "previous" => ("backward.fill", 17.),
        "play-pause" if text == "Pause" => ("pause.fill", 23.),
        "play-pause" => ("play.fill", 23.),
        "next" => ("forward.fill", 17.),
        "shuffle" => ("shuffle", 16.),
        "repeat" if text == "Repeat: One" => ("repeat.1", 16.),
        "repeat" => ("repeat", 16.),
        "save" if text.starts_with("Remove") => ("checkmark.circle.fill", 19.),
        "save" => ("plus.circle", 19.),
        "view-lyrics" => ("quote.bubble", 13.),
        "view-queue" => ("list.bullet", 13.),
        _ => ("music.note", 26.),
    }
}

fn style_button(button: &NSButton, id: &str, text: &str) {
    let label = NSString::from_str(text);
    let (name, size) = glyph(id, text);
    button.setBordered(false);
    button.setFont(Some(&NSFont::systemFontOfSize(size)));
    button.setImagePosition(NSCellImagePosition::ImageOnly);
    let icon = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        Some(&label),
    );
    button.setImage(icon.as_deref());
    if matches!(id, "view-lyrics" | "view-queue") {
        button.setImagePosition(NSCellImagePosition::ImageLeft);
        button.setTitle(&NSString::from_str(if id == "view-lyrics" {
            "  Lyrics"
        } else {
            "  Up Next"
        }));
    }
    let tint = match id {
        "shuffle" if text == "Shuffle: On" => NSColor::systemGreenColor(),
        "repeat" if text != "Repeat: Off" => NSColor::systemGreenColor(),
        "save" if text.starts_with("Remove") => NSColor::systemGreenColor(),
        "shuffle" | "repeat" | "save" | "view-lyrics" | "view-queue" => {
            NSColor::secondaryLabelColor()
        }
        _ => NSColor::labelColor(),
    };
    button.setContentTintColor(Some(&tint));
    button.setToolTip(Some(&label));
    // Voice Control asks for a button by the words on it.
    let spoken = NSString::from_str(crate::tray::spoken_label(id, text));
    unsafe {
        let _: () = msg_send![button,setAccessibilityLabel:&*spoken];
    }
}

struct Player {
    art: Retained<NSButton>,
    file: Option<std::path::PathBuf>,
    slider: Retained<NSSlider>,
    elapsed: Retained<NSTextField>,
    total: Retained<NSTextField>,
    uri: String,
    pending: Option<(String, u32)>,
    /// The song whose timeline is being dragged. Playback leaves the slider
    /// alone until it is let go.
    dragged: Option<String>,
    clock: Option<(u32, u32)>,
}

impl Player {
    fn new(
        view: &NSView,
        art: Retained<NSButton>,
        actions: &MenuBarActions,
        mtm: MainThreadMarker,
    ) -> Self {
        rounded(&art, 12.);
        art.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        let slider = unsafe {
            NSSlider::sliderWithValue_minValue_maxValue_target_action(
                0.,
                0.,
                1.,
                Some(actions),
                Some(sel!(seek:)),
                mtm,
            )
        };
        slider.setFrame(frame(60., 100., 212., 26.));
        slider.setContinuous(true);
        slider.setEnabled(false);
        let label = NSString::from_str("Playback position");
        unsafe {
            let _: () = msg_send![&*slider,setAccessibilityLabel:&*label];
        }
        view.addSubview(&slider);
        let elapsed = caption(view, frame(16., 105., 45., 16.), 11., mtm);
        let total = caption(view, frame(271., 105., 45., 16.), 11., mtm);
        unsafe {
            let _: () = msg_send![&*total,setAlignment:2isize];
        }
        Self {
            art,
            file: None,
            slider,
            elapsed,
            total,
            uri: String::new(),
            pending: None,
            dragged: None,
            clock: None,
        }
    }

    /// Gives VoiceOver the time, where it would read the slider's own value,
    /// in milliseconds.
    fn speak_time(&self, elapsed: &str, total: &str) {
        let spoken = NSString::from_str(&format!("{elapsed} of {total}"));
        unsafe {
            let cell: Option<Retained<NSObject>> = msg_send![&*self.slider, cell];
            if let Some(cell) = cell {
                let _: () = msg_send![&*cell,setAccessibilityValueDescription:&*spoken];
            }
            let _: () = msg_send![&*self.slider,setAccessibilityValueDescription:&*spoken];
        }
    }

    /// The slider moved to `position`. A drag only shows the time under it;
    /// letting go seeks, in the song the drag began on.
    fn slide(&mut self, position: u32, dragging: bool) {
        let song = self.dragged.take().unwrap_or_else(|| self.uri.clone());
        if dragging {
            let elapsed = crate::util::format_duration_ms(position);
            self.elapsed.setStringValue(&NSString::from_str(&elapsed));
            self.speak_time(&elapsed, &self.total.stringValue().to_string());
            self.dragged = Some(song);
        } else {
            // The next update shows where playback really is.
            self.clock = None;
            self.pending = Some((song, position));
        }
    }

    fn update(
        &mut self,
        now: Option<&crate::app::NowPlaying>,
        file: Option<&std::path::Path>,
        mtm: MainThreadMarker,
    ) {
        if self.file.as_deref() != file {
            self.file = file.map(ToOwned::to_owned);
            let image = file.and_then(|path| {
                NSImage::initWithContentsOfFile(mtm.alloc(), &NSString::from_str(path.to_str()?))
            });
            if let Some(image) = image {
                self.art.setImage(Some(&image));
            } else {
                style_button(&self.art, "view-now-playing", "Now Playing");
            }
        }
        if self.dragged.is_some() {
            if NSEvent::pressedMouseButtons() & 1 == 1 {
                return;
            }
            // Let go somewhere the slider did not hear of.
            self.dragged = None;
            self.clock = None;
        }
        let uri = now.map_or("", |n| n.uri.as_str());
        if self.uri != uri {
            uri.clone_into(&mut self.uri);
            self.clock = None;
        }
        let enabled = now.is_some_and(|n| n.can_control && n.duration_ms > 0);
        if self.slider.isEnabled() != enabled {
            self.slider.setEnabled(enabled);
        }
        let clock = now.map(|n| (n.position_ms.min(n.duration_ms) / 1000, n.duration_ms));
        if self.clock != clock || (clock.is_none() && self.slider.maxValue() > 1.) {
            self.clock = clock;
            let (sec, duration) = clock.unwrap_or_default();
            self.slider.setMaxValue(f64::from(duration.max(1)));
            self.slider.setDoubleValue(f64::from(sec * 1000));
            let elapsed = crate::util::format_duration_ms(sec * 1000);
            let total = crate::util::format_duration_ms(duration);
            self.elapsed.setStringValue(&NSString::from_str(&elapsed));
            self.total.setStringValue(&NSString::from_str(&total));
            self.speak_time(&elapsed, &total);
        }
    }
}

enum Control {
    Text(Retained<NSTextField>),
    Button(Retained<NSButton>),
}

impl Control {
    fn label(&self, id: &str, text: &str) {
        let label = NSString::from_str(crate::tray::mini_label(id, text));
        match self {
            Self::Text(field) => field.setStringValue(&label),
            Self::Button(button) => style_button(button, id, text),
        }
    }

    fn visible(&self, id: &str, visible: bool) {
        match self {
            Self::Text(field) => field.setHidden(!visible && id != "now-title"),
            Self::Button(button) => button.setHidden(!visible),
        }
    }

    fn enabled(&self, enabled: bool) {
        if let Self::Button(button) = self {
            button.setEnabled(enabled);
        }
    }
}

struct Entry {
    id: &'static str,
    menu: Retained<NSMenuItem>,
    control: Option<Control>,
}

struct Controller {
    bridge: Arc<Bridge>,
    status: Retained<NSStatusItem>,
    menu: Retained<NSMenu>,
    popover: Retained<NSPopover>,
    player: Player,
    entries: Vec<Entry>,
    _actions: Retained<MenuBarActions>,
}

impl Controller {
    fn new(
        config: &Config,
        bridge: Arc<Bridge>,
        colour: IconColour,
        tooltip: &str,
        mtm: MainThreadMarker,
    ) -> Self {
        let actions = MenuBarActions::new(mtm, bridge.clone());
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(24.0);
        let menu = NSMenu::initWithTitle(mtm.alloc(), &NSString::from_str(&config.title));
        menu.setAutoenablesItems(false);
        let view = NSView::initWithFrame(
            mtm.alloc(),
            NSRect::new(NSPoint::ZERO, NSSize::new(332.0, 206.0)),
        );
        let strip = transport(&view, mtm);
        let mut entries = Vec::new();
        for (index, item) in config.menu.iter().enumerate() {
            let MenuItem::Action {
                id,
                label,
                enabled,
                visible,
            } = item
            else {
                menu.addItem(&NSMenuItem::separatorItem(mtm));
                continue;
            };
            let native = unsafe {
                NSMenuItem::initWithTitle_action_keyEquivalent(
                    mtm.alloc(),
                    &NSString::from_str(label),
                    Some(sel!(choose:)),
                    &NSString::new(),
                )
            };
            unsafe {
                native.setTarget(Some(&actions));
            }
            native.setTag(index as isize);
            native.setEnabled(*enabled);
            native.setHidden(!visible);
            menu.addItem(&native);
            let control = crate::tray::mini_frame(id).map(|[x, y, width, height]| {
                let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(width, height));
                let control = if id.starts_with("now-") {
                    let field = caption(&view, frame, 13., mtm);
                    if *id == "now-title" {
                        field.setFont(Some(&NSFont::boldSystemFontOfSize(15.)));
                        field.setTextColor(Some(&NSColor::labelColor()));
                    }
                    Control::Text(field)
                } else {
                    let button = if !matches!(*id, "previous" | "play-pause" | "next") {
                        player_button(&view, frame, &actions, mtm)
                    } else {
                        player_button(
                            &strip,
                            strip.convertRect_fromView(frame, Some(&view)),
                            &actions,
                            mtm,
                        )
                    };
                    button.setTag(index as isize);
                    Control::Button(button)
                };
                control.label(id, label);
                control.enabled(*enabled);
                control.visible(id, *visible);
                control
            });
            entries.push(Entry {
                id,
                menu: native,
                control,
            });
        }
        let button = |id: &str| {
            entries
                .iter()
                .find_map(|e| match &e.control {
                    Some(Control::Button(b)) if e.id == id => Some(b.clone()),
                    _ => None,
                })
                .expect("mini-player button in tray config")
        };
        let player = Player::new(&view, button("view-now-playing"), &actions, mtm);
        let content = NSViewController::init(mtm.alloc());
        content.setView(&view);
        let popover = NSPopover::init(mtm.alloc());
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setContentViewController(Some(&content));
        popover.setContentSize(NSSize::new(332.0, 206.0));
        if let Some(button) = status.button(mtm) {
            unsafe {
                button.setTarget(Some(&actions));
                button.setAction(Some(sel!(toggle:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
            button.setToolTip(Some(&NSString::from_str(tooltip)));
        }
        bridge.shown.store(true, Ordering::Release);
        let controller = Self {
            bridge,
            status,
            menu,
            popover,
            player,
            entries,
            _actions: actions,
        };
        controller.icon(config.icon, config.template_icon, colour, mtm);
        controller
    }

    fn icon(
        &self,
        draw: DrawIcon,
        template: Option<DrawIcon>,
        colour: IconColour,
        mtm: MainThreadMarker,
    ) {
        let mut pixels = template.unwrap_or(draw)(44);
        if colour != IconColour::Original {
            let value = if colour == IconColour::White { 255 } else { 0 };
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel[..3].fill(value);
            }
        }
        let mut bytes = Vec::new();
        if image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(&pixels, 44, 44, image::ExtendedColorType::Rgba8)
            .is_err()
        {
            return;
        }
        if let Some(image) = NSImage::initWithData(mtm.alloc(), &NSData::with_bytes(&bytes))
            && let Some(button) = self.status.button(mtm)
        {
            image.setSize(NSSize::new(22.0, 22.0));
            image.setTemplate(template.is_some() && colour == IconColour::Original);
            button.setImage(Some(&image));
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.bridge.shown.store(false, Ordering::Release);
        self.popover.close();
        NSStatusBar::systemStatusBar().removeStatusItem(&self.status);
    }
}

fn with_controller(id: u64, apply: impl FnOnce(&mut Controller, MainThreadMarker)) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    CONTROLLER.with(|slot| {
        if let Ok(mut controller) = slot.try_borrow_mut()
            && let Some(controller) = controller
                .as_mut()
                .filter(|controller| controller.bridge.id == id)
        {
            apply(controller, mtm);
        }
    });
}

fn popup(id: u64, context: bool) {
    let mut native = None;
    with_controller(id, |controller, mtm| {
        if let Some(button) = controller.status.button(mtm) {
            native = Some((controller.menu.clone(), controller.popover.clone(), button));
        }
    });
    let Some((menu, popover, button)) = native else {
        return;
    };
    if context {
        popover.close();
        menu.popUpMenuPositioningItem_atLocation_inView(None, NSPoint::ZERO, Some(&button));
    } else if popover.isShown() {
        popover.close();
    } else {
        popover.showRelativeToRect_ofView_preferredEdge(button.bounds(), &button, NSRectEdge::MinY);
    }
}

pub(crate) struct Tray {
    config: Config,
    bridge: Arc<Bridge>,
    colour: IconColour,
    tooltip: String,
    dock: fastframe_tray::Dock,
}

impl Tray {
    pub(crate) fn spawn(config: Config, wake: impl Fn() + Send + Sync + 'static) -> Option<Self> {
        let ids = config
            .menu
            .iter()
            .map(|item| match item {
                MenuItem::Action { id, .. } => Some(*id),
                MenuItem::Separator => None,
            })
            .collect();
        let bridge = Arc::new(Bridge {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            ids,
            events: Mutex::new(VecDeque::new()),
            shown: AtomicBool::new(false),
            wake: Box::new(wake),
        });
        let dock_bridge = bridge.clone();
        let dock = fastframe_tray::Dock::spawn(move || (dock_bridge.wake)());
        Some(Self {
            tooltip: config.title.clone(),
            config,
            bridge,
            colour: IconColour::Original,
            dock,
        })
    }

    pub(crate) fn create_item(&mut self) {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        if self.is_shown() {
            return;
        }
        CONTROLLER.with(|slot| {
            let mut slot = slot.borrow_mut();
            *slot = Some(Controller::new(
                &self.config,
                self.bridge.clone(),
                self.colour,
                &self.tooltip,
                mtm,
            ));
        });
    }

    pub(crate) fn update_player(
        &self,
        now: Option<&crate::app::NowPlaying>,
        file: Option<&std::path::Path>,
    ) {
        with_controller(self.bridge.id, |c, mtm| c.player.update(now, file, mtm));
    }

    pub(crate) fn take_seek(&self) -> Option<(String, u32)> {
        let mut pending = None;
        with_controller(self.bridge.id, |c, _| pending = c.player.pending.take());
        pending
    }

    pub(crate) fn toggle_player(&self) {
        popup(self.bridge.id, false);
    }

    pub(crate) fn attach(&mut self) {
        self.create_item();
        self.dock.attach();
        // winit brings the app forward only at its first launch, so a window
        // opened again from the menu bar would come up behind another app's.
        if let Some(mtm) = MainThreadMarker::new() {
            #[allow(deprecated)]
            NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
        }
    }
    pub(crate) fn is_shown(&self) -> bool {
        self.bridge.shown.load(Ordering::Acquire)
    }
    pub(crate) fn events(&self) -> Vec<Event> {
        let mut events: Vec<_> = self
            .bridge
            .events
            .lock()
            .map(|mut events| events.drain(..).collect())
            .unwrap_or_default();
        events.extend(self.dock.events());
        events
    }

    pub(crate) fn set_label(&mut self, id: &str, label: impl Into<String>) {
        let label = label.into();
        for item in &mut self.config.menu {
            if let MenuItem::Action {
                id: key,
                label: value,
                ..
            } = item
                && *key == id
            {
                *value = label.clone();
            }
        }
        with_controller(self.bridge.id, |controller, _| {
            for entry in &controller.entries {
                if entry.id == id {
                    entry.menu.setTitle(&NSString::from_str(&label));
                    if let Some(control) = &entry.control {
                        control.label(id, &label);
                    }
                }
            }
        });
    }

    pub(crate) fn set_enabled(&mut self, id: &str, enabled: bool) {
        for item in &mut self.config.menu {
            if let MenuItem::Action {
                id: key,
                enabled: value,
                ..
            } = item
                && *key == id
            {
                *value = enabled;
            }
        }
        with_controller(self.bridge.id, |controller, _| {
            for entry in &controller.entries {
                if entry.id == id {
                    entry.menu.setEnabled(enabled);
                    if let Some(control) = &entry.control {
                        control.enabled(enabled);
                    }
                }
            }
        });
    }

    pub(crate) fn set_visible(&mut self, id: &str, visible: bool) {
        for item in &mut self.config.menu {
            if let MenuItem::Action {
                id: key,
                visible: value,
                ..
            } = item
                && *key == id
            {
                *value = visible;
            }
        }
        with_controller(self.bridge.id, |controller, _| {
            for entry in &controller.entries {
                if entry.id == id {
                    entry.menu.setHidden(!visible);
                    if let Some(control) = &entry.control {
                        control.visible(id, visible);
                    }
                }
            }
        });
    }

    pub(crate) fn set_icon_colour(&mut self, colour: IconColour) {
        if self.colour == colour {
            return;
        }
        self.colour = colour;
        with_controller(self.bridge.id, |controller, mtm| {
            controller.icon(self.config.icon, self.config.template_icon, colour, mtm)
        });
    }

    pub(crate) fn set_tooltip(&mut self, text: impl Into<String>) {
        let text = text.into();
        if self.tooltip == text {
            return;
        }
        self.tooltip = text.clone();
        with_controller(self.bridge.id, |controller, mtm| {
            if let Some(button) = controller.status.button(mtm) {
                button.setToolTip(Some(&NSString::from_str(&text)));
            }
        });
    }
}

unsafe extern "C" {
    static _dispatch_main_q: [u8; 0];
    fn dispatch_async_f(
        queue: *const u8,
        context: *mut std::ffi::c_void,
        work: extern "C" fn(*mut std::ffi::c_void),
    );
}

extern "C" fn remove_item(context: *mut std::ffi::c_void) {
    let id = unsafe { *Box::from_raw(context.cast::<u64>()) };
    CONTROLLER.with(|slot| {
        if let Ok(mut slot) = slot.try_borrow_mut()
            && slot
                .as_ref()
                .is_some_and(|controller| controller.bridge.id == id)
        {
            *slot = None;
        }
    });
}

impl Drop for Tray {
    fn drop(&mut self) {
        if !self.is_shown() {
            return;
        }
        let context = Box::into_raw(Box::new(self.bridge.id)).cast();
        if MainThreadMarker::new().is_some() {
            remove_item(context);
        } else {
            unsafe {
                dispatch_async_f(
                    &_dispatch_main_q as *const _ as *const u8,
                    context,
                    remove_item,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn symbols_distinguish_playback() {
        assert_eq!(glyph("play-pause", "Play").0, "play.fill");
        assert_eq!(glyph("play-pause", "Pause").0, "pause.fill");
    }

    #[test]
    fn native_commands_preserve_ids_and_ignore_separators_and_invalid_tags() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let wake_count = wakes.clone();
        let bridge = Bridge {
            id: 0,
            ids: vec![Some("play-pause"), None, Some("view-lyrics")],
            events: Mutex::new(VecDeque::new()),
            shown: AtomicBool::new(false),
            wake: Box::new(move || {
                wake_count.fetch_add(1, Ordering::Relaxed);
            }),
        };
        for tag in [2, 0, 1, -1, isize::MAX] {
            bridge.choose(tag);
        }
        assert_eq!(
            *bridge.events.lock().unwrap(),
            VecDeque::from([Event::Menu("view-lyrics"), Event::Menu("play-pause")])
        );
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn tray_updates_are_kept_before_appkit_attaches() {
        let config = Config {
            id: "test-rustispot-mini",
            title: "RustiSpot".into(),
            icon: |_| Vec::new(),
            template_icon: None,
            themed_icon: false,
            menu: vec![MenuItem::action("play-pause", "Play")],
        };
        let mut tray = Tray::spawn(config, || {}).unwrap();
        tray.set_tooltip("Rosewood - Bonobo");
        tray.set_label("play-pause", "Pause");
        tray.set_enabled("play-pause", false);
        tray.set_visible("play-pause", false);
        tray.set_icon_colour(IconColour::White);
        assert_eq!(tray.tooltip, "Rosewood - Bonobo");
        assert_eq!(tray.colour, IconColour::White);
        assert!(matches!(&tray.config.menu[0], MenuItem::Action {
            id: "play-pause", label, enabled: false, visible: false
        } if label == "Pause"));
        assert!(!tray.is_shown());
    }

    #[test]
    fn native_wake_runs_after_releasing_the_event_queue() {
        let unlocked = Arc::new(AtomicBool::new(false));
        let signal = unlocked.clone();
        let bridge = Arc::new_cyclic(|weak: &std::sync::Weak<Bridge>| {
            let weak = weak.clone();
            Bridge {
                id: 0,
                ids: Vec::new(),
                events: Mutex::new(VecDeque::new()),
                shown: AtomicBool::new(false),
                wake: Box::new(move || {
                    let bridge = weak.upgrade().unwrap();
                    signal.store(bridge.events.try_lock().is_ok(), Ordering::Relaxed);
                }),
            }
        });
        bridge.push(Event::Show);
        assert!(unlocked.load(Ordering::Relaxed));
    }
}
