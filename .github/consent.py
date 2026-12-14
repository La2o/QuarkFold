"""Check public acceptance records. No code from the PR or comment is executed."""

import hashlib
import json
import os
from pathlib import Path
import re
import sys
import urllib.request

REPO = "La2o/QuarkFold"
URL = f"https://github.com/{REPO}"
ROOT = Path(__file__).resolve().parents[1]
DIGEST = hashlib.sha256((ROOT / "CLA.md").read_bytes()).hexdigest()
TITLE = "QuarkFold CLA 1.0"
STATEMENT = (
    f"I agree to the {TITLE} (SHA-256 {DIGEST}). I have authority to contribute. "
    "I keep my rights and grant royalty-free commercial sublicensing rights. "
    "I authorize La2o to exercise the licensed rights independently and keep 100% of "
    "project licensing revenue. I contribute without payment."
)


def require(condition, message):
    if not condition:
        raise ValueError(message)


def get(path):
    request = urllib.request.Request(
        f"https://api.github.com/repos/{REPO}/{path}",
        headers={"Authorization": "Bearer " + os.environ["GH_TOKEN"],
                 "Accept": "application/vnd.github+json"},
    )
    with urllib.request.urlopen(request, timeout=20) as response:
        return json.load(response)


def pages(fetch, path):
    for n in range(1, 101):
        items = fetch(f"{path}?per_page=100&page={n}")
        require(isinstance(items, list), "Unexpected API response.")
        yield from items
        if len(items) < 100:
            return
    raise ValueError("Too many records. Arrange manual review.")


def account(person):
    require(person and person["type"] == "User" and type(person["id"]) is int,
            "Unlinked or automated author. Review the source and link each human author.")
    return person["id"]


def check(event, issue, fetch=get):
    repo = event["repository"]
    require(repo["full_name"] == REPO, "This check is for the official repository.")
    owner = account(repo["owner"])
    number = int(event["number"])
    pr = fetch(f"pulls/{number}")
    head = event["pull_request"]["head"]["sha"]
    require(pr["head"]["sha"] == head and pr["base"]["sha"] == event["pull_request"]["base"]["sha"],
            "Pull request changed. Check the current revision.")
    require(0 < pr["commits"] <= 250, "Split oversized pull requests for review.")
    authors = {account(pr["user"])}
    commits = list(pages(fetch, f"pulls/{number}/commits"))
    require(len(commits) == pr["commits"] and commits[-1]["sha"] == head,
            "Incomplete or stale commit list.")
    for item in commits:
        require(not re.search(r"(?im)^\s*co-authored-by\s*:", item["commit"]["message"]),
                "Check co-authors. Ask for separate, attributed commits before merging.")
        authors.add(account(item["author"]))
    needed = authors - {owner}
    evidence = {"repository": REPO, "owner_id": owner,
                "pr": number, "head": head, "base": pr["base"]["sha"],
                "commit_ids": [c["sha"] for c in commits], "cla_sha256": DIGEST,
                "account_ids": sorted(authors), "receipts": []}
    if not needed:
        return evidence
    require(issue.isascii() and issue.isdecimal() and int(issue) > 0,
            "Maintainer must set QF_CLA_ISSUE to the official issue number.")
    thread = fetch(f"issues/{issue}")
    require("pull_request" not in thread and account(thread["user"]) == owner
            and thread["title"] == TITLE and STATEMENT in thread["body"],
            "The signing issue must match the owner, agreement and version.")
    evidence["signing_issue"] = int(issue)
    for comment in pages(fetch, f"issues/{issue}/comments"):
        user = comment.get("user")
        if (not user or user["type"] != "User" or user["id"] not in needed
                or comment["created_at"] != comment["updated_at"]
                or comment["body"].strip() != STATEMENT):
            continue
        needed.remove(user["id"])
        evidence["receipts"].append({
            "account_id": user["id"], "login": user["login"], "text": STATEMENT,
            "comment_id": comment["id"], "url": comment["html_url"],
            "accepted_at": comment["created_at"],
        })
        if not needed:
            return evidence
    raise ValueError(f"Missing acceptance from GitHub account IDs {sorted(needed)}. "
                     f"Read {URL}/issues/{issue}, sign if you agree and request a rerun.")


if __name__ == "__main__":
    if sys.argv[1:] == ["--statement"]:
        print(STATEMENT)
        sys.exit(0)
    try:
        data = check(json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text()),
                     os.environ.get("QF_CLA_ISSUE", ""))
        Path("consent.json").write_text(json.dumps(data, indent=2) + "\n")
        print("Acceptance check passed. Review authorship and third-party rights before merging.")
    except (ValueError, OSError, KeyError, TypeError, IndexError) as exc:
        sys.exit(f"Contributor check failed: {exc}")
