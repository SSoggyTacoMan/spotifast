import copy
import importlib.util
from pathlib import Path
import unittest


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

    def request(self, path, method="GET"):
        if method == "POST":
            self.posts.append(path)
            return None
        if "/actions/runs/" in path:
            return self.run
        if "/git/ref/" in path:
            return {"object": {"sha": self.sha}}

    def pages(self, path, key=None):
        if key == "jobs":
            return iter(self.jobs)
        if "/pulls" in path:
            return iter([self.pull])
        return iter(self.annotations)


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
        self.api.request = lambda path, method="GET": (
            None if "/git/ref/" in path else FakeAPI.request(self.api, path, method))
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

    def test_http_404_is_absent_resource_other_errors_propagate(self):
        import io
        import urllib.error
        api = module.GitHub.__new__(module.GitHub)
        api.base = "https://api.example"
        api.token = ""
        raised = urllib.error.HTTPError("u", 404, "nf", {}, io.BytesIO(b""))
        api.request
        original = module.urllib.request.urlopen
        module.urllib.request.urlopen = lambda *a, **k: (_ for _ in ()).throw(raised)
        try:
            self.assertIsNone(api.request("/missing"))
        finally:
            module.urllib.request.urlopen = original


if __name__ == "__main__":
    unittest.main()
