"""Synthetic REST responses only. Run python .github/test_consent.py."""

import unittest
from consent import check, REPO, STATEMENT, TITLE


def user(i):
    return {"id": i, "login": f"user{i}", "type": "User"}


def comment(i):
    return {"id": 80+i, "html_url": "https://example.org/receipt",
            "user": user(i), "created_at": "t", "updated_at": "t", "body": STATEMENT}


class Consent(unittest.TestCase):
    def setUp(self):
        self.event = {"number": 5, "repository": {"full_name": REPO, "owner": user(1)},
                      "pull_request": {"base": {"sha": "base"}, "head": {"sha": "abc"}}}
        self.pr = {**self.event["pull_request"], "user": user(2), "commits": 1}
        self.commit = {"author": user(2), "commit": {"message": "fix"}, "sha": "abc"}
        self.thread = {"title": TITLE, "user": user(1), "body": STATEMENT}
        self.comments = [comment(2)]
        self.api = {"pulls/5": self.pr, "pulls/5/commits?per_page=100&page=1": [self.commit],
                    "issues/10": self.thread, "issues/10/comments?per_page=100&page=1": self.comments}

    def run_check(self):
        return check(self.event, "10", self.api.__getitem__)

    def test_signed(self):
        evidence = self.run_check()
        self.assertEqual(evidence["receipts"][0]["account_id"], 2)
        self.assertEqual(evidence["commit_ids"], ["abc"])
        self.assertEqual(evidence["signing_issue"], 10)
        self.assertEqual(evidence["receipts"][0]["text"], STATEMENT)

    def test_only_owner(self):
        self.pr["user"] = self.commit["author"] = user(1)
        self.assertEqual(check(self.event, "", self.api.__getitem__)["receipts"], [])

    def test_unsigned(self):
        self.comments.clear()
        self.assertRaises(ValueError, self.run_check)

    def test_wrong_user(self):
        self.comments[:] = [comment(3)]
        self.assertRaises(ValueError, self.run_check)

    def test_wrong_digest(self):
        self.comments[0]["body"] = STATEMENT.replace("SHA-256 ", "SHA-256 f")
        self.assertRaises(ValueError, self.run_check)

    def test_quoted_statement(self):
        self.comments[0]["body"] = "> " + STATEMENT
        self.assertRaises(ValueError, self.run_check)

    def test_edited(self):
        self.comments[0]["updated_at"] = "later"
        self.assertRaises(ValueError, self.run_check)

    def test_wrong_issue_owner(self):
        self.thread["user"] = user(2)
        self.assertRaises(ValueError, self.run_check)

    def test_new_agreement(self):
        self.thread["body"] = "old version"
        self.assertRaises(ValueError, self.run_check)

    def test_missing_config(self):
        self.assertRaises(ValueError, check, self.event, "", self.api.__getitem__)

    def test_extra_author(self):
        self.commit["author"] = user(3)
        self.assertRaises(ValueError, self.run_check)
        self.comments.append(comment(3))
        self.assertEqual(len(self.run_check()["receipts"]), 2)

    def test_coauthor(self):
        self.commit["commit"]["message"] = "fix\n\nCo-Authored-By: someone"
        self.assertRaises(ValueError, self.run_check)

    def test_unlinked(self):
        self.commit["author"] = None
        self.assertRaises(ValueError, self.run_check)

    def test_oversized(self):
        self.pr["commits"] = 251
        self.assertRaises(ValueError, self.run_check)

    def test_partial(self):
        self.pr["commits"] = 2
        self.assertRaises(ValueError, self.run_check)

    def test_stale_head(self):
        self.pr["head"] = {"sha": "other"}
        self.assertRaises(ValueError, self.run_check)

    def test_pages(self):
        self.comments[:] = [comment(3)] * 100
        self.api["issues/10/comments?per_page=100&page=2"] = [comment(2)]
        self.assertEqual(len(self.run_check()["receipts"]), 1)


if __name__ == "__main__":
    unittest.main()
