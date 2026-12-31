import json
import os
import urllib.error
import urllib.parse
import urllib.request


ALLOCATION_ERROR = "The job was not acquired by Runner of type hosted even after multiple attempts"
RETRIABLE_CONCLUSIONS = ("failure", "cancelled", "startup_failure")
MAX_AUTOMATIC_RETRIES = 3


class GitHub:
    def __init__(self):
        self.base = os.environ["GITHUB_API_URL"]
        self.token = os.environ["GH_TOKEN"]

    def request(self, path, method="GET", *, missing_ok=False):
        request = urllib.request.Request(
            self.base + path,
            headers={"Authorization": f"Bearer {self.token}",
                     "Accept": "application/vnd.github+json",
                     "X-GitHub-Api-Version": "2022-11-28"},
            method=method,
        )
        try:
            with urllib.request.urlopen(request, timeout=60) as response:
                body = response.read()
                return json.loads(body) if body else None
        except urllib.error.HTTPError as error:
            if method == "GET" and missing_ok and error.code == 404:
                error.close()
                return None
            raise

    def pages(self, path, key=None):
        page = 1
        separator = "&" if "?" in path else "?"
        while True:
            data = self.request(f"{path}{separator}per_page=100&page={page}")
            if data is None:
                return
            items = data[key] if key else data
            yield from items
            if len(items) < 100:
                return
            page += 1


def numeric_id(value):
    try:
        number = int(value)
    except (TypeError, ValueError):
        return None
    return number if 0 < number < 2**63 else None


def head_is_current(api, prefix, run):
    if run["event"] == "pull_request":
        # The payload's pull_requests list is often empty, so find the PR by
        # head. Works for forks and reveals closed PRs, which are stale.
        owner = urllib.parse.quote(run["head_repository"]["owner"]["login"])
        branch = urllib.parse.quote(run["head_branch"], safe="")
        pulls = api.pages(f"{prefix}/pulls?head={owner}:{branch}&state=all")
        return any(pull["state"] == "open" and pull["head"]["sha"] == run["head_sha"]
                   for pull in pulls)
    # Branch runs and merge-queue runs validate against the head ref. A
    # disappeared gh-readonly-queue/... ref means the run was superseded.
    branch = urllib.parse.quote(run["head_branch"], safe="")
    ref = api.request(f"{prefix}/git/ref/heads/{branch}", missing_ok=True)
    return ref is not None and ref["object"]["sha"] == run["head_sha"]


def unstarted_failure(job):
    return (job["conclusion"] in RETRIABLE_CONCLUSIONS
            and not job.get("runner_id") and not job.get("steps"))


def allocation_annotation(api, prefix, job):
    job_id = numeric_id(job["id"])
    if job_id is None:
        return False
    annotations = api.pages(f"{prefix}/check-runs/{job_id}/annotations")
    return any(item["message"].strip() == ALLOCATION_ERROR for item in annotations)


def same_execution(job, previous):
    identity = ("name", "started_at", "completed_at")
    return (all(job.get(field) for field in identity)
            and all(job.get(field) == previous.get(field)
                    for field in (*identity, "conclusion", "runner_id")))


def original_allocation_annotation(api, prefix, job, run):
    run_id = numeric_id(run["id"])
    for attempt in range(run["run_attempt"] - 1, 0, -1):
        jobs = api.pages(f"{prefix}/actions/runs/{run_id}/attempts/{attempt}/jobs", "jobs")
        for previous in jobs:
            if (same_execution(job, previous) and unstarted_failure(previous)
                    and allocation_annotation(api, prefix, previous)):
                return True
    return False


def candidate(api, prefix, job, run):
    return (unstarted_failure(job)
            and (allocation_annotation(api, prefix, job)
                 or original_allocation_annotation(api, prefix, job, run)))


def retry(api, repo, event):
    run = event["workflow_run"]
    run_id = numeric_id(run["id"])
    if (run["name"] != "CI" or run["status"] != "completed" or run_id is None
            or run["conclusion"] not in RETRIABLE_CONCLUSIONS
            or run["run_attempt"] > MAX_AUTOMATIC_RETRIES):
        return []
    prefix = f"/repos/{repo}"
    current = api.request(f"{prefix}/actions/runs/{run_id}")
    if (current is None or current["status"] != "completed"
            or current["run_attempt"] != run["run_attempt"]):
        return []
    if not head_is_current(api, prefix, run):
        return []
    jobs = api.pages(f"{prefix}/actions/runs/{run_id}/jobs", "jobs")
    for job in jobs:
        job_id = numeric_id(job["id"])
        if job_id is not None and candidate(api, prefix, job, run):
            api.request(f"{prefix}/actions/jobs/{job_id}/rerun", method="POST")
            return [job_id]
    return []


if __name__ == "__main__":
    with open(os.environ["GITHUB_EVENT_PATH"]) as source:
        event = json.load(source)
    print("Retried runner-allocation jobs:", retry(GitHub(), os.environ["GITHUB_REPOSITORY"], event))
