import copy
import importlib.util
from pathlib import Path
import unittest
from unittest.mock import patch
import urllib.error


spec = importlib.util.spec_from_file_location(
    "retry_runner", Path(__file__).with_name("retry-runner-allocation.py")
)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class FakeAPI:
    def __init__(self):
        self.posts = []
        self.run = {"status": "completed", "run_attempt": 1}
        self.sha = "current"
        self.pull = {"state": "open", "head": {"sha": "current"}}
        self.jobs = [{"id": 10, "conclusion": "cancelled", "runner_id": 0, "steps": []}]
        self.annotations = [{"message": module.ALLOCATION_ERROR}]
        self.annotations_by_id = {}
        self.history = {}
        self.paths = []

    def request(self, path, method="GET", *, missing_ok=False):
        if method == "POST":
            self.posts.append(path)
            return None
        if "/actions/runs/" in path:
            return self.run
        if "/git/ref/" in path:
            return {"object": {"sha": self.sha}}

    def pages(self, path, key=None):
        self.paths.append(path)
        if "/attempts/" in path:
            return iter(self.history.get(int(path.split("/attempts/")[1].split("/")[0]), []))
        if key == "jobs":
            return iter(self.jobs)
        if "/pulls" in path:
            return iter([self.pull])
        job_id = int(path.split("/check-runs/")[1].split("/")[0])
        return iter(self.annotations_by_id.get(job_id, self.annotations))


class RetryTests(unittest.TestCase):
    def setUp(self):
        self.api = FakeAPI()
        self.event = {"workflow_run": {
            "id": 1, "name": "CI", "status": "completed", "conclusion": "failure",
            "run_attempt": 1, "event": "push",
            "head_repository": {"full_name": "owner/repo", "owner": {"login": "owner"}},
            "head_branch": "main", "head_sha": "current", "pull_requests": [],
        }}

    def retry(self):
        return module.retry(self.api, "owner/repo", self.event)

    def test_retries_only_allocation_failure(self):
        self.assertEqual(self.retry(), [10])
        self.assertEqual(self.api.posts, ["/repos/owner/repo/actions/jobs/10/rerun"])

    def test_startup_failure_is_retried(self):
        self.event["workflow_run"]["conclusion"] = "startup_failure"
        self.api.jobs[0]["conclusion"] = "startup_failure"
        self.assertEqual(self.retry(), [10])
        self.assertEqual(len(self.api.posts), 1)

    def test_retries_one_job_per_completed_run_without_retrying_test_failures(self):
        failed = {"id": 9, "conclusion": "failure", "runner_id": 42, "steps": []}
        second = dict(self.api.jobs[0], id=11)
        self.api.jobs = [failed, self.api.jobs[0], second]
        self.assertEqual(self.retry(), [10])
        self.assertEqual(len(self.api.posts), 1)

    def test_three_retry_limit(self):
        for attempt in (1, 2, 3):
            with self.subTest(attempt=attempt):
                self.event["workflow_run"]["run_attempt"] = attempt
                self.api.run["run_attempt"] = attempt
                self.assertEqual(self.retry(), [10])
                self.api.posts.clear()
        self.event["workflow_run"]["run_attempt"] = 4
        self.api.run["run_attempt"] = 4
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_rejects_out_of_range_and_non_numeric_ids(self):
        for value in (0, -1, 2**63, "abc/../jobs", None):
            with self.subTest(value=value):
                self.assertIsNone(module.numeric_id(value))
        self.assertEqual(module.numeric_id("10"), 10)

    def test_annotation_message_is_matched_stripped(self):
        self.api.annotations = [{"message": f"  {module.ALLOCATION_ERROR}\n"}]
        self.assertEqual(self.retry(), [10])

    def test_ignores_non_retriable_run_conclusions(self):
        for conclusion in ("success", "timed_out", "action_required", "neutral", "skipped"):
            with self.subTest(conclusion=conclusion):
                event = copy.deepcopy(self.event)
                event["workflow_run"]["conclusion"] = conclusion
                self.assertEqual(module.retry(self.api, "owner/repo", event), [])
        self.assertEqual(self.api.posts, [])

    def test_current_annotation_does_not_read_history(self):
        self.event["workflow_run"]["run_attempt"] = 3
        self.api.run["run_attempt"] = 3
        self.assertEqual(self.retry(), [10])
        self.assertFalse(any("/attempts/" in path for path in self.api.paths))

    def test_ignores_other_workflows_success_and_bad_ids(self):
        for key, value in [("name", "Release"), ("conclusion", "success"),
                           ("status", "in_progress"), ("id", "abc/../jobs")]:
            with self.subTest(key=key):
                event = copy.deepcopy(self.event)
                event["workflow_run"][key] = value
                self.assertEqual(module.retry(self.api, "owner/repo", event), [])
        self.assertEqual(self.api.posts, [])

    def test_ignores_real_failures_and_user_cancellation(self):
        for message in ["Tests failed", "The operation was canceled.",
                        "Due to capacity constraints, jobs may experience longer queue times."]:
            with self.subTest(message=message):
                self.api.annotations = [{"message": message}]
                self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_never_retries_a_job_that_started(self):
        for key, value in [("runner_id", 42), ("steps", [{"name": "Set up job"}]),
                           ("conclusion", "success"), ("id", "../../jobs")]:
            with self.subTest(key=key):
                original = copy.deepcopy(self.api.jobs)
                self.api.jobs[0][key] = value
                self.assertEqual(self.retry(), [])
                self.api.jobs = original
        self.assertEqual(self.api.posts, [])

    def test_ignores_superseded_branch(self):
        self.api.sha = "newer"
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_merge_group_ref_is_checked(self):
        self.event["workflow_run"]["event"] = "merge_group"
        self.event["workflow_run"]["head_branch"] = "gh-readonly-queue/main/pr-1"
        self.assertEqual(self.retry(), [10])
        # A queue branch that already disappeared is stale, not an error.
        self.api.request = lambda path, method="GET", **kwargs: (
            None if "/git/ref/" in path else FakeAPI.request(self.api, path, method, **kwargs))
        self.api.posts.clear()
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_pull_request_head_is_validated_through_base_repo(self):
        self.event["workflow_run"]["event"] = "pull_request"
        self.event["workflow_run"]["head_repository"] = {
            "full_name": "contributor/spotifast", "owner": {"login": "contributor"}}
        self.event["workflow_run"]["head_branch"] = "fix"
        self.assertEqual(self.retry(), [10])
        self.api.posts.clear()
        self.api.pull = {"state": "closed", "head": {"sha": "current"}}
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])
        self.api.pull = {"state": "open", "head": {"sha": "newer"}}
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_ignores_duplicate_events_after_another_retry(self):
        for key, value in [("status", "queued"), ("run_attempt", 2)]:
            with self.subTest(key=key):
                self.api.run = {"status": "completed", "run_attempt": 1, key: value}
                self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_paginates_jobs_and_annotations(self):
        api = module.GitHub.__new__(module.GitHub)
        paths = []

        def request(path):
            paths.append(path)
            items = list(range(100)) if path.endswith("&page=1") else [100]
            return {"jobs": items} if "/jobs?" in path else items

        api.request = request
        for key, path in [("jobs", "/jobs"), (None, "/annotations")]:
            with self.subTest(key=key):
                self.assertEqual(list(api.pages(path, key)), list(range(101)))
        self.assertEqual(len(paths), 4)
        paths.clear()
        list(api.pages("/pulls?head=o:b&state=all"))
        self.assertIn("per_page=100&page=1", paths[0])

    def test_http_404_is_only_absent_for_opted_in_get_lookups(self):
        api = module.GitHub.__new__(module.GitHub)
        api.base = "https://api.example"
        api.token = ""
        for method, missing_ok, code in [("GET", True, 404), ("GET", False, 404),
                                         ("POST", False, 404), ("POST", True, 404),
                                         ("GET", True, 403), ("GET", True, 500)]:
            with self.subTest(method=method, missing_ok=missing_ok, code=code):
                error = urllib.error.HTTPError("https://api.example", code, "error", {}, None)
                with patch.object(module.urllib.request, "urlopen", side_effect=error):
                    if method == "GET" and missing_ok and code == 404:
                        self.assertIsNone(api.request("/missing", method, missing_ok=True))
                    else:
                        with self.assertRaises(urllib.error.HTTPError):
                            api.request("/missing", method, missing_ok=missing_ok)
                error.close()

    def test_missing_branch_is_skipped_but_other_branch_errors_propagate(self):
        self.api.base = "https://api.example"
        self.api.token = ""
        original = self.api.request

        def request(path, method="GET", **kwargs):
            if "/git/ref/" in path:
                return module.GitHub.request(self.api, path, method, **kwargs)
            return original(path, method, **kwargs)

        self.api.request = request
        for code in (404, 403, 500):
            with self.subTest(code=code):
                error = urllib.error.HTTPError("https://api.example", code, "error", {}, None)
                with patch.object(module.urllib.request, "urlopen", side_effect=error):
                    if code == 404:
                        self.assertEqual(self.retry(), [])
                    else:
                        with self.assertRaises(urllib.error.HTTPError):
                            self.retry()
                error.close()
                self.assertEqual(self.api.posts, [])

    def test_rejected_rerun_is_not_reported_as_success(self):
        self.api.base = "https://api.example"
        self.api.token = ""
        original = self.api.request

        def request(path, method="GET", **kwargs):
            if method == "POST":
                return module.GitHub.request(self.api, path, method, **kwargs)
            return original(path, method, **kwargs)

        self.api.request = request
        error = urllib.error.HTTPError("https://api.example", 404, "not found", {}, None)
        with patch.object(module.urllib.request, "urlopen", side_effect=error):
            with self.assertRaises(urllib.error.HTTPError):
                self.retry()
        error.close()

    def carried_over_jobs(self, attempt):
        self.event["workflow_run"]["run_attempt"] = attempt
        self.api.run["run_attempt"] = attempt
        original = dict(id=10, name="test (macos-latest)", conclusion="cancelled",
                        runner_id=0, steps=[], started_at="2026-12-31T14:00:00Z",
                        completed_at="2026-12-31T14:15:00Z")
        self.api.history[1] = [original]
        self.api.annotations_by_id[10] = [{"message": module.ALLOCATION_ERROR}]
        self.api.annotations = []
        for previous in range(2, attempt):
            self.api.history[previous] = [dict(original, id=10 + previous)]
        carried = dict(original, id=20)
        self.api.jobs = [dict(original, id=19, conclusion="success", runner_id=42), carried]
        return original, carried

    def test_carried_over_allocation_failure_uses_original_annotation(self):
        for attempt in (2, 3):
            with self.subTest(attempt=attempt):
                self.carried_over_jobs(attempt)
                self.assertEqual(self.retry(), [20])
                self.assertEqual(self.api.posts, ["/repos/owner/repo/actions/jobs/20/rerun"])
                self.assertIn("/repos/owner/repo/actions/runs/1/attempts/1/jobs", self.api.paths)
                self.api.posts.clear()

    def test_history_must_match_the_same_execution(self):
        for key, value in [("name", "test (ubuntu-latest)"),
                           ("started_at", "2026-12-31T13:00:00Z"),
                           ("completed_at", "2026-12-31T13:15:00Z"),
                           ("conclusion", "failure"), ("runner_id", 42),
                           ("steps", [{"name": "Tests"}])]:
            with self.subTest(key=key):
                original, _ = self.carried_over_jobs(2)
                original[key] = value
                self.assertEqual(self.retry(), [])
                self.assertEqual(self.api.posts, [])

    def test_history_without_execution_identity_or_allocation_annotation_is_not_retried(self):
        for key in ("name", "started_at", "completed_at"):
            with self.subTest(key=key):
                original, carried = self.carried_over_jobs(2)
                original.pop(key)
                carried.pop(key)
                self.assertEqual(self.retry(), [])
                self.assertEqual(self.api.posts, [])
        self.carried_over_jobs(2)
        self.api.annotations_by_id[10] = [{"message": "The operation was canceled."}]
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])


if __name__ == "__main__":
    unittest.main()
