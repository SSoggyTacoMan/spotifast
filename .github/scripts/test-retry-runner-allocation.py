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
        self.pull_state = "open"
        self.jobs = [{"id": 10, "conclusion": "cancelled", "runner_id": 0, "steps": []}]
        self.annotations = [{"message": module.ALLOCATION_ERROR}]

    def request(self, path, method="GET"):
        if method == "POST":
            self.posts.append(path)
        elif "/actions/runs/" in path:
            return self.run
        elif "/pulls/" in path:
            return {"state": self.pull_state, "head": {"sha": self.sha}}
        else:
            return {"object": {"sha": self.sha}}

    def pages(self, path, key=None):
        return iter(self.jobs if key == "jobs" else self.annotations)


class RetryTests(unittest.TestCase):
    def setUp(self):
        self.api = FakeAPI()
        self.event = {"workflow_run": {
            "id": 1, "name": "CI", "status": "completed", "conclusion": "failure",
            "run_attempt": 1, "head_repository": {"full_name": "owner/repo"},
            "head_branch": "main", "head_sha": "current", "pull_requests": [],
        }}

    def retry(self):
        return module.retry(self.api, "owner/repo", self.event)

    def test_retries_only_allocation_failure(self):
        self.assertEqual(self.retry(), [10])
        self.assertEqual(self.api.posts, ["/repos/owner/repo/actions/jobs/10/rerun"])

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

    def test_ignores_other_workflows_success_and_foreign_repositories(self):
        for key, value in [("name", "Release"), ("conclusion", "success"),
                           ("status", "in_progress"),
                           ("head_repository", {"full_name": "fork/repo"})]:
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
                           ("conclusion", "success")]:
            with self.subTest(key=key):
                original = copy.deepcopy(self.api.jobs)
                self.api.jobs[0][key] = value
                self.assertEqual(self.retry(), [])
                self.api.jobs = original
        self.assertEqual(self.api.posts, [])

    def test_ignores_superseded_branch_and_pull_request(self):
        self.api.sha = "newer"
        self.assertEqual(self.retry(), [])
        self.event["workflow_run"]["pull_requests"] = [{"number": 12}]
        self.assertEqual(self.retry(), [])
        self.assertEqual(self.api.posts, [])

    def test_current_pull_request_is_retried_but_closed_one_is_not(self):
        self.event["workflow_run"]["pull_requests"] = [{"number": 12}]
        self.assertEqual(self.retry(), [10])
        self.api.posts.clear()
        self.api.pull_state = "closed"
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


if __name__ == "__main__":
    unittest.main()
