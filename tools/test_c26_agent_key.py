#!/usr/bin/env python3
"""C26's two scans over astra-plugin-cli: environment reads and the client's name.

    python3 tools/test_c26_agent_key.py        # what the `couplings` job runs

`agent_key.rs` reads its two URL overrides through one `env::var(name)` inside
the closure `pick`. A scan that took `name` for a variable's name saw nothing
there, so a later `pick("GITHUB_TOKEN", …)` passed. And `use ureq as h;` named
the HTTP client without `ureq::`. Each case below is the line that used to pass.
"""
import importlib.util
import pathlib
import unittest

HERE = pathlib.Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("crm", HERE / "check-registry-mirrors.py")
crm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(crm)

PICK = """
let pick = |name: &str, d: &str| std::env::var(name).ok();
"""
CONSTS = {"ENV_ID_URL": "ASTRA_ID_URL", "ENV_PLUGINS_URL": "ASTRA_PLUGINS_URL"}


class EnvReads(unittest.TestCase):
    def names(self, rel, text):
        reads, bad = crm.env_reads([(rel, text)], CONSTS)
        return sorted({n for _, _, n in reads}), bad

    def test_pick_resolves_to_its_call_sites(self):
        text = PICK + "pick(ENV_ID_URL, A); pick(ENV_PLUGINS_URL, B);"
        names, bad = self.names(crm.AGENT_KEY_RS, text)
        self.assertEqual(names, ["ASTRA_ID_URL", "ASTRA_PLUGINS_URL"])
        self.assertEqual(bad, [])

    def test_a_third_pick_is_seen_and_is_a_credential(self):
        text = PICK + 'pick(ENV_ID_URL, A); pick("GITHUB_TOKEN", B);'
        names, _ = self.names(crm.AGENT_KEY_RS, text)
        self.assertIn("GITHUB_TOKEN", names)
        self.assertTrue(crm.CREDENTIAL_ENV.search("GITHUB_TOKEN"))

    def test_name_outside_agent_key_is_unresolved(self):
        names, bad = self.names("src/other.rs", PICK + "pick(ENV_ID_URL, A);")
        self.assertEqual(names, [])
        self.assertEqual(len(bad), 1)

    def test_another_identifier_is_unresolved(self):
        _, bad = self.names(crm.AGENT_KEY_RS, "std::env::var(which)")
        self.assertEqual(len(bad), 1)

    def test_name_with_no_pick_calls_is_unresolved(self):
        _, bad = self.names(crm.AGENT_KEY_RS, PICK)
        self.assertEqual(len(bad), 1)


class UreqNamed(unittest.TestCase):
    def test_aliases_and_paths_match(self):
        for line in ("ureq::get(u)", "use ureq as h;", "use ureq::Agent;",
                     "extern crate ureq as h;", "use {ureq, x};", "use ::ureq as h;"):
            self.assertTrue(crm.UREQ_USE.search(line), line)

    def test_other_words_do_not(self):
        for line in ('let wire = ["ureq", "ureq_proto"];', "// ureq is the client", "use ureq_proto::x;"):
            self.assertFalse(crm.UREQ_USE.search(line), line)


class TagPushAndGithubReads(unittest.TestCase):
    def test_a_write_request_is_seen(self):
        for line in ("self.agent.post(&url)", "req.send_json(body)", ".delete (&u)"):
            self.assertTrue(crm.GITHUB_WRITES.search(line), line)
        for line in ("self.agent.get(&url)", ".header(\"Accept\", x)", "self.get(&path)?"):
            self.assertFalse(crm.GITHUB_WRITES.search(line), line)

    def test_a_forced_or_wholesale_push_is_seen(self):
        for arg in ('"-f"', '"--force"', '"--force-with-lease"', '"--delete"', '"--tags"',
                    '"+refs/tags/v1:refs/tags/v1"'):
            self.assertTrue(crm.FORCE_PUSH.search(arg), arg)
        for arg in ('"--no-follow-tags"', '"--recurse-submodules=no"', '"-C"', '"refs/tags/{t}"'):
            self.assertFalse(crm.FORCE_PUSH.search(arg), arg)

    def test_a_forced_refspec_is_seen_outside_the_argument_list(self):
        for line in ('format!("+refs/tags/{t}")', 'format!("+{name}:{name}")'):
            self.assertTrue(crm.FORCE_REFSPEC.search(line), line)
        self.assertFalse(crm.FORCE_REFSPEC.search('git(root, &["update-ref", "-d", &name])'))

    def test_a_push_across_lines_is_seen(self):
        found = crm.GIT_PUSH.search('git(root, &[\n    "push",\n    "--force", "origin"])')
        self.assertTrue(found and crm.FORCE_PUSH.search(found[0]))
        self.assertFalse(crm.GIT_PUSH.search('"push" if on_indent => {}'))


if __name__ == "__main__":
    unittest.main()
