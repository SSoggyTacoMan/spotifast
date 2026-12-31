import json
import os
import urllib.parse
import urllib.request


ALLOCATION_ERROR = "The job was not acquired by Runner of type hosted even after multiple attempts"


class GitHub:
    def __init__(self):
        self.base = os.environ["GITHUB_API_URL"]
        self.token = os.environ["GH_TOKEN"]

    def request(self, path, method="GET"):
        request = urllib.request.Request(
            self.base + path,
            headers={"Authorization": f"Bearer {self.token}",
                     "Accept": "application/vnd.github+json",
                     "X-GitHub-Api-Version": "2022-11-28"},
            method=method,
        )
        with urllib.request.urlopen(request, timeout=60) as response:
            body = response.read()
            return json.loads(body) if body else None

    def pages(self, path, key=None):
        page = 1
        while True:
            data = self.request(f"{path}?per_page=100&page={page}")
            items = data[key] if key else data
            yield from items
            if len(items) < 100:
                return
            page += 1


def retry(api, repo, event):
    run = event["workflow_run"]
    if (run["name"] != "CI" or run["status"] != "completed"
            or run["conclusion"] not in ("failure", "cancelled")
            or run["run_attempt"] >= 3
            or run["head_repository"]["full_name"] != repo):
        return []
    prefix = f"/repos/{repo}"
    current = api.request(f"{prefix}/actions/runs/{run['id']}")
    if current["status"] != "completed" or current["run_attempt"] != run["run_attempt"]:
        return []
    pulls = run["pull_requests"]
    if pulls:
        for pull in pulls:
            head = api.request(f"{prefix}/pulls/{pull['number']}")
            if head["state"] != "open" or head["head"]["sha"] != run["head_sha"]:
                return []
    else:
        branch = urllib.parse.quote(run["head_branch"], safe="")
        head = api.request(f"{prefix}/git/ref/heads/{branch}")
        if head["object"]["sha"] != run["head_sha"]:
            return []
    jobs = api.pages(
        f"{prefix}/actions/runs/{run['id']}/jobs", "jobs"
    )
    for job in jobs:
        if (job["conclusion"] not in ("failure", "cancelled")
                or job.get("runner_id") or job.get("steps")):
            continue
        annotations = api.pages(f"{prefix}/check-runs/{job['id']}/annotations")
        if not any(item["message"].strip() == ALLOCATION_ERROR for item in annotations):
            continue
        api.request(f"{prefix}/actions/jobs/{job['id']}/rerun", method="POST")
        return [job["id"]]
    return []


if __name__ == "__main__":
    with open(os.environ["GITHUB_EVENT_PATH"]) as source:
        event = json.load(source)
    print("Retried runner-allocation jobs:", retry(GitHub(), os.environ["GITHUB_REPOSITORY"], event))
