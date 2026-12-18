#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Minice — https://minice.ai
"""tools/check-content-goldens.py is green on this tree, and a check that has
only ever seen a green tree has not shown it can see anything. Two kinds of
test below, the shape tools/test_check_games_goldens.py uses:

  * golden flips — take a real golden, change the ONE fact its rule reads,
    and assert the verdict flips with it;
  * rule mutations — break one rule INSIDE the checker (the guard the design
    note §10 names: "merge the two key sets", "let Unknown through", "drop
    the rule") and assert the whole run turns red on exactly the goldens that
    rule exists for. A rule whose mutation leaves the run green guards nothing.

    python3 tools/test_check_content_goldens.py -v

No network. No writes outside the OS temp directory.
"""

from __future__ import annotations

import contextlib
import copy
import hashlib
import importlib.util
import io
import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

_spec = importlib.util.spec_from_file_location("cgold", ROOT / "tools/check-content-goldens.py")
cg = importlib.util.module_from_spec(_spec)
sys.modules["cgold"] = cg
_spec.loader.exec_module(cg)
C = cg.C

V = cg.load_json("vectors.json")
TRUST = cg.load_json("trust/trust.json")["signed"]


def run_quiet() -> tuple[int, str]:
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        rc = cg.main()
    return rc, buf.getvalue()


def failed(out: str) -> list[str]:
    return [line[5:].split(" — ")[0] for line in out.splitlines() if line.startswith("FAIL ")]


class Mutation:
    """Patch one attribute of the checker module, restore it afterwards."""

    def __init__(self, name: str, value):
        self.name, self.value = name, value

    def __enter__(self):
        self.old = getattr(cg, self.name)
        setattr(cg, self.name, self.value)

    def __exit__(self, *exc):
        setattr(cg, self.name, self.old)


class EndToEnd(unittest.TestCase):
    def test_the_real_tree_is_green(self):
        r = subprocess.run([sys.executable, str(ROOT / "tools/check-content-goldens.py")],
                           capture_output=True, text=True, cwd=ROOT)
        self.assertEqual(r.returncode, 0, r.stdout[-3000:] + r.stderr)
        self.assertIn("all checks pass", r.stdout)

    def test_the_generator_and_the_schemas_are_current(self):
        for cmd in (["testdata/content/gen.py", "--check"], ["tools/gen-content-schemas.py", "--check"]):
            r = subprocess.run([sys.executable, *cmd], capture_output=True, text=True, cwd=ROOT)
            self.assertEqual(r.returncode, 0, r.stdout + r.stderr)


class Primitives(unittest.TestCase):
    def test_rfc8032_vector_1(self):
        seed = bytes.fromhex("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
        self.assertEqual(C.public_key(seed).hex(), "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a")
        sig = C.sign(seed, b"")
        self.assertTrue(sig.hex().startswith("e5564300c360ac729086e2cc806e828a"))
        self.assertTrue(C.verify(C.public_key(seed), b"", sig))

    def test_verify_is_strict_about_s(self):
        seed = C.test_seed("strictness")
        sig = C.sign(seed, b"m")
        s = int.from_bytes(sig[32:], "little") + C._L  # the malleable twin a permissive verifier accepts
        self.assertFalse(C.verify(C.public_key(seed), b"m", sig[:32] + s.to_bytes(32, "little")))

    def test_jcs_sorts_by_utf16_not_code_point(self):
        # by code point U+E000 sorts first; in UTF-16 code units U+1F600 (0xD83D…) sorts first. RFC 8785 is UTF-16.
        doc = {"": 1, "\U0001f600": 2}
        self.assertEqual(C.jcs(doc).decode("utf-8"), '{"\U0001f600":2,"":1}')

    def test_a_changed_byte_moves_the_part_digest(self):
        files = {"animpack.toml": b'name = "wave"\n', "clips/a.fbx": b"FBX-A", "clips/b.fbx": b"FBX-B"}
        self.assertEqual(C.part_digest(files, root=""), V["part_digest"][0]["part_digest"])
        files["clips/b.fbx"] = b"FBX-C"
        self.assertNotEqual(C.part_digest(files, root=""), V["part_digest"][0]["part_digest"])

    def test_the_part_digest_ignores_input_order_but_not_names(self):
        a = {"x/b": b"1", "x/a": b"2"}
        self.assertEqual(C.part_digest(a, root="x"), C.part_digest(dict(reversed(list(a.items()))), root="x"))
        self.assertNotEqual(C.part_digest(a, root="x"), C.part_digest({"x/c": b"1", "x/a": b"2"}, root="x"))

    def test_the_part_root_and_the_single_file_rule(self):
        pack = {"animpack.toml": b"t", "clips/a.fbx": b"A"}
        inside = {f"animpacks/moves (2)/{k}": v for k, v in pack.items()}
        self.assertEqual(C.part_digest(pack, root=""), C.part_digest(inside, root="animpacks/moves (2)"))
        self.assertEqual(C.part_digest({"a.vrm": b"x"}, root=None), C.part_digest({"b/c.vrm": b"x"}, root=None))


class EverySemanticGoldenBreaksExactlyItsRule(unittest.TestCase):
    def test_the_named_rule_passes_on_valid_and_fails_on_the_golden(self):
        n = 0
        for section, doc in (("index", "index"), ("withdrawn", "withdrawn")):
            for v in V[section]:
                if v.get("check") != "semantic":
                    continue
                n += 1
                valid = cg.load_json(f"{section}/{v['kind']}/valid.json")["signed"]
                bad = cg.load_json(v["file"])["signed"]
                rule = cg.rules_for(v["kind"], doc)[v["rule"]]
                ctx = {"now": v.get("now", V["now"]), "kind": v["kind"]}
                self.assertTrue(rule(valid, ctx), f"{v['rule']} refuses the VALID {v['kind']} {doc}")
                self.assertFalse(rule(bad, ctx), f"{v['rule']} accepts {v['file']}")
        self.assertGreater(n, 20)


class GoldenFlips(unittest.TestCase):
    def test_restoring_the_act_makes_security_pairs_pass(self):
        s = copy.deepcopy(cg.load_json("withdrawn/commands/security-reason-retired-act.json")["signed"])
        self.assertFalse(cg.rule_security_pairs(s, {}))
        s["rows"][0]["act"] = "security"
        self.assertTrue(cg.rule_security_pairs(s, {}))

    def test_fixing_next_not_before_restores_the_kinds_keys(self):
        doc = copy.deepcopy(cg.load_json("trust/kind-keys/next-not-later.json"))
        self.assertEqual(cg.kind_keys_for(doc, "commands", V["now"]), [])
        next(r for r in doc["kind_keys"] if r["kind"] == "commands" and r["role"] == "next")["not_before"] = "2026-12-01T00:00:00Z"
        self.assertEqual(len(cg.kind_keys_for(doc, "commands", V["now"])), 2)

    def test_a_re_signed_tampered_index_verifies_again(self):
        env = copy.deepcopy(cg.load_json("index/commands/tampered-after-signing.json"))
        self.assertEqual(cg.verify_doc(env, "commands", "index", TRUST, V["now"])[1], "signature-invalid")
        seed = C.test_seed("astra-commands-2026a")
        env["signatures"] = [{"key_id": "astra-commands-2026a",
                              "sig": C.b64(C.sign(seed, C.signing_digest("astra.commands.index/1", env["signed"])))}]
        self.assertEqual(cg.verify_doc(env, "commands", "index", TRUST, V["now"])[0], "astra-commands-2026a")

    def test_declaring_the_hotkey_makes_the_trigger_golden_pass(self):
        cmd = cg.load_json("commands/hostile/undeclared-trigger-cap.command.json")
        with self.assertRaises(cg.Refusal):
            cg.ingest_command(cmd, {"capabilities": ["plays_audio"], "danger": "low", "requires": []})
        got = cg.ingest_command(cmd, {"capabilities": ["binds_hotkey", "plays_audio"], "danger": "low", "requires": []})
        self.assertEqual(got["capabilities"], ["binds_hotkey", "plays_audio"])

    def test_startup_and_schedule_are_their_own_words(self):
        caps = cg.derive_command(cg.load_json("commands/valid/morning.command.json"))["capabilities"]
        self.assertIn("on_startup", caps)
        self.assertNotIn("on_event:startup", caps)
        caps = cg.derive_command(cg.load_json("commands/valid/roll-dice.command.json"))["capabilities"]
        self.assertIn("on_schedule", caps)


def _all_keys(member, kind, now):
    """Mutation: merge every kind's keys (and the index keys) into one set."""
    out = []
    for r in member.get("kind_keys", []):
        if r.get("alg") == "ed25519" and C.unb64(r.get("public_key", "")):
            out.append((r["key_id"], C.unb64(r["public_key"])))
    for r in member.get("index_keys", []):
        out.append((r["key_id"], C.unb64(r["public_key"])))
    return out


class RuleMutationsTurnTheRunRed(unittest.TestCase):
    def assertRedOn(self, mutation: Mutation, *names: str):
        with mutation:
            rc, out = run_quiet()
        self.assertEqual(rc, 1, f"the run stayed green under the mutation of {mutation.name}")
        got = failed(out)
        for n in names:
            self.assertTrue(any(n in f for f in got), f"{n} did not fail; failed: {got}")

    def test_merging_the_key_sets(self):
        self.assertRedOn(Mutation("kind_keys_for", _all_keys),
                         "index/commands/signed-by-models-key", "index/commands/signed-by-index-key")

    def test_letting_unknown_through(self):
        orig = cg.vrm_verdict
        self.assertRedOn(Mutation("vrm_verdict", lambda raw, path="": "allowed" if orig(raw, path) == "unknown" else orig(raw, path)),
                         "archives/vrm-no-meta")

    def test_reading_only_the_first_meta(self):
        orig = cg.vrm_verdict
        self.assertRedOn(Mutation("vrm_verdict", lambda raw, path="": "allowed" if orig(raw, path) == "conflict" else orig(raw, path)),
                         "archives/vrm-metas-disagree")

    def test_dropping_the_exec_and_network_rule(self):
        self.assertRedOn(Mutation("EXEC_CAPS", set()), "commands/build-and-ask")

    def test_skipping_unknown_action_types(self):
        caps = dict(cg.ACTION_CAPS)
        caps["download_and_run"] = []
        self.assertRedOn(Mutation("ACTION_CAPS", caps), "commands/unknown-node-action")

    def test_skipping_unknown_node_types(self):
        self.assertRedOn(Mutation("NODE_TYPES", cg.NODE_TYPES | {"teleport"}), "commands/unknown-node")

    def test_accepting_an_unknown_event_name(self):
        self.assertRedOn(Mutation("KNOWN_EVENTS", cg.KNOWN_EVENTS | {"usb_inserted"}), "commands/unknown-event-name")

    def test_raising_the_entry_cap(self):
        self.assertRedOn(Mutation("MAX_ENTRIES", 20000), "archives/entries-10001")

    def test_forgetting_the_stored_rule(self):
        self.assertRedOn(Mutation("STORED_ONLY", ()), "archives/deflated-vrm")

    def test_trusting_the_ratio(self):
        self.assertRedOn(Mutation("MAX_RATIO", 10**9), "archives/ratio-bomb")

    def test_a_non_sticky_client(self):
        def forgetful(sc, now, member):
            states = []
            for f in sc["sequence"]:
                rows = cg.load_json(f)["signed"]["rows"]
                states.append("disarmed" if any(r["id"] == sc["installed"]["id"] for r in rows) else "armed")
            return states
        self.assertRedOn(Mutation("scenario_sticky", forgetful), "scenario/sticky-security")

    def test_a_looser_withdrawn_bound(self):
        self.assertRedOn(Mutation("WITHDRAWN_MAX_AGE", 7201), "scenario/withdrawn-freshness")

    def test_one_domain_for_everything(self):
        orig = C.signing_digest
        with Mutation("verify_doc", lambda env, kind, doc, member, now, retired=frozenset():
                      _verify_any_domain(env, kind, member, now, orig)):
            rc, out = run_quiet()
        self.assertEqual(rc, 1)
        self.assertTrue(any("signed-under-models-domain" in f for f in failed(out)), failed(out))

    def test_no_one_way_switch(self):
        orig = cg.verify_doc
        self.assertRedOn(Mutation("verify_doc", lambda env, kind, doc, member, now, retired=frozenset():
                                  orig(env, kind, doc, member, now)), "scenario/one-way-switch",
                         "scenario/one-way-switch-index-retires-index",
                         "scenario/one-way-switch-withdrawn-retires-withdrawn")

    def test_a_pack_digest_that_is_a_part_digest(self):
        orig = cg.scenario_ingest_refs

        def lax(sc, now, member, what):
            try:
                return orig(sc, now, member, what)
            except cg.Refusal as r:
                if r.code.endswith("_DIGEST"):
                    return "accept"
                raise
        self.assertRedOn(Mutation("scenario_ingest_refs", lax), "scenario/pack-member-digest",
                         "scenario/character-requires-digest")


def _verify_any_domain(env, kind, member, now, digest_fn):
    """Mutation: accept a signature over ANY content domain of the kind's keys."""
    for d in ("index", "withdrawn"):
        for other in cg.KINDS:
            dig = digest_fn(f"astra.{other}.{d}/1", env.get("signed"))
            for s in env.get("signatures") or []:
                for kid, pk in cg.kind_keys_for(member, kind, now):
                    if C.verify(pk, dig, C.unb64(s["sig"]) or b""):
                        return kid, None
    return None, "signature-invalid"


class SelfAttackFixes(unittest.TestCase):
    """The four classes the author's own attack found (OPEN.md O-20, O-21):
    each guard is removed in turn and the run must go red on its golden."""

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_a_last_wins_loader(self):
        import json as _json
        self.assertRedOn(Mutation("load_json", lambda rel: _json.loads((cg.DATA / rel).read_text(encoding="utf-8"))),
                         "index/commands/duplicate-member-name", "commands/duplicate-type-key")

    def test_a_lax_glb_reader(self):
        orig = cg.C.strict_loads
        lax = lambda t: __import__("json").loads(t if isinstance(t, str) else t.decode("utf-8"))  # noqa: E731
        cg.C.strict_loads = lax
        try:
            rc, out = run_quiet()
        finally:
            cg.C.strict_loads = orig
        self.assertEqual(rc, 1)
        got = failed(out)
        for n in ("archives/vrm-duplicate-key", "archives/manifest-duplicate-key"):
            self.assertTrue(any(n in f for f in got), got)

    def test_no_tiling_rule(self):
        orig = cg.walk_zip

        def untiled(b):
            # re-run the walk with the tiling loop's refusals swallowed
            try:
                return orig(b)
            except cg.Refusal as r:
                if "gap" in r.detail or "overlap" in r.detail or "between the last" in r.detail:
                    return {"\0order": b"[]"}
                raise
        self.assertRedOn(Mutation("walk_zip", untiled), "archives/gap-between-entries", "archives/overlapping-entries")

    def test_a_fetch_clock_only(self):
        self.assertRedOn(Mutation("WITHDRAWN_MAX_DOC_AGE", 8 * 86400), "scenario/withdrawn-freshness")

    def test_an_unparseable_range_failing_open(self):
        def fail_open(version, rng):
            try:
                return cg.in_range(version, rng)
            except (ValueError, AttributeError):
                return False  # the mutation: an unparseable range covers NOTHING
        self.assertRedOn(Mutation("covers", fail_open),
                         "scenario/unparseable-range-covers-all")


class F15ExtractorMatchesAstra(unittest.TestCase):
    """Astra origin/main 5d5ae5e83: the three places the first draft's tables disagreed."""

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_execute_always_a_shell(self):
        self.assertRedOn(Mutation("EXECUTE_OPEN_MODE", "\0never"), "commands/open-file")

    def test_linear_actions_take_node_types(self):
        self.assertRedOn(Mutation("LINEAR_TAGS", cg.LINEAR_TAGS | {"open_file"}), "commands/linear-open-file")

    def test_event_name_read_from_the_node_itself(self):
        orig_derive = cg.derive_command

        def derive(cmd):
            cmd = copy.deepcopy(cmd)
            for n in ((cmd.get("workflow") or {}).get("nodes") or {}).values():
                d = n.get("data") or {}
                if n.get("node_type") == "trigger" and "event_name" in d:
                    d["config"] = {"event_name": d["event_name"]}  # the old reading: the name wherever it is
            return orig_derive(cmd)
        self.assertRedOn(Mutation("derive_command", derive), "commands/event-node-no-config")


class PortableCommandSchemaTable(unittest.TestCase):
    """cg.COMMAND_SCHEMA_TABLE states, per command golden, whether the
    vendored portable-command schema must accept or refuse it. Three ways
    that table (or the schema behind it) could stop meaning anything, each
    turning the run red on exactly the golden(s) it breaks."""

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_dropping_a_required_field_turns_its_golden_red(self):
        # greet is tag "pass": SpeakAction requires `text`. Removing it from
        # ONLY this golden (every other read is untouched) must turn exactly
        # this golden red -- the same class of defect as #154's
        # notify.message / wait.milliseconds / condition.expression, caught
        # here instead of three more times.
        orig = cg.command_golden_doc

        def mutated(relpath):
            doc = orig(relpath)
            if relpath == "commands/valid/greet.command.json":
                doc = copy.deepcopy(doc)
                del doc["actions"][0]["text"]
            return doc
        self.assertRedOn(Mutation("command_golden_doc", mutated), "commands/valid/greet.command.json")

    def test_a_schema_that_accepts_everything_turns_the_hostile_expectations_red(self):
        # An empty JSON Schema ({}) has no keyword for schemalite to check, so
        # it accepts every document -- the same failure mode as a schema file
        # quietly losing its content. Every "pass"/"blind-*"/"semantic" row
        # stays green (the schema was already expected to accept them); the
        # "fail" rows -- hostile vectors the real schema correctly refuses --
        # flip to red, because the table expected a refusal this gutted
        # schema no longer gives.
        self.assertRedOn(Mutation("_SCHEMAS", {"portable-command-v1.schema.json": {}}),
                          "commands/hostile/unknown-action.command.json",
                          "commands/hostile/unknown-trigger.command.json",
                          "commands/hostile/linear-open-file.command.json")

    def test_reclassifying_a_hostile_golden_as_expected_pass_is_caught(self):
        # unknown-action really is refused by the schema (download_and_run
        # matches no Action tag). Relabelling its table row "pass" claims the
        # opposite; the schema's real answer (still "fail") now disagrees
        # with the table, which is exactly the drift this table exists to
        # catch rather than silently inherit from whoever last edited it.
        table = dict(cg.COMMAND_SCHEMA_TABLE)
        table["commands/hostile/unknown-action.command.json"] = "pass"
        self.assertRedOn(Mutation("COMMAND_SCHEMA_TABLE", table), "commands/hostile/unknown-action.command.json")

    def test_the_floor_catches_a_gutted_table(self):
        # Half the table deleted (never mind which half) must drop the count
        # below the pinned floor -- a smaller table is a red run, not a
        # smaller green one.
        table = dict(sorted(cg.COMMAND_SCHEMA_TABLE.items())[: len(cg.COMMAND_SCHEMA_TABLE) // 2])
        self.assertRedOn(Mutation("COMMAND_SCHEMA_TABLE", table),
                          "every command golden is schema-checked",
                          "COMMAND_SCHEMA_TABLE matches the command goldens on disk exactly")


def _swallowing(detail_words, fallback=None):
    """A walk_zip mutation: the refusal whose detail names one of `detail_words` is not raised."""
    orig = cg.walk_zip

    def walk(b):
        try:
            return orig(b)
        except cg.Refusal as r:
            if any(w in r.detail for w in detail_words):
                return fallback(b) if fallback else {"\0order": b"[]"}
            raise
    return walk


class F1CountCoversTheDirectory(unittest.TestCase):
    def test_trusting_the_count(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["more than the end record counts"])),
            "archives/count-short-of-directory")

    def test_the_golden_hides_a_real_entry(self):
        b = (cg.DATA / "archives/hostile/count-short-of-directory.astrachar").read_bytes()
        self.assertEqual(b.count(b"PK\x01\x02"), 3)
        self.assertEqual(int.from_bytes(b[-12:-10], "little"), 2)


class F5DataDescriptors(unittest.TestCase):
    def test_an_unread_descriptor(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["the data descriptor disagrees"])), "archives/descriptor-crc-differs")

    def test_bit3_allowed_on_stored(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["bit 3 on a Stored entry"])), "archives/stored-bit3")

    def test_bit3_compared_on_one_side_only(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["local and central headers disagree"])), "archives/bit3-local-only")

    def test_valid_descriptors_are_accepted_both_ways(self):
        for n in ("model-aiko-descriptor", "model-aiko-descriptor-nosig"):
            raw = (cg.DATA / f"archives/valid/{n}.astrachar").read_bytes()
            self.assertEqual(cg.ingest_bundle(raw, {})["verdict"], "accept", n)


class F7DirectoryOrderIsFileOrder(unittest.TestCase):
    def test_order_unchecked(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["order is not the file's order"])), "archives/manifest-first-by-offset")

    def test_the_golden_is_last_in_the_directory_only(self):
        b = (cg.DATA / "archives/hostile/manifest-first-by-offset.astrachar").read_bytes()
        self.assertEqual(b[30:30 + len("astrachar.json")], b"astrachar.json")
        cd = b.rfind(b"PK\x01\x02")
        self.assertEqual(b[cd + 46:cd + 46 + len("astrachar.json")], b"astrachar.json")


class F8NoZip64(unittest.TestCase):
    def test_zip64_markers_tolerated(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("walk_zip", _swallowing(["zip64 sentinel", "zip64 extra"])),
            "archives/zip64-extra", "archives/zip64-size-sentinel", "archives/zip64-offset-sentinel")

    def test_cd_size_sentinel_tolerated(self):
        orig = cg.end_record

        def lax(b):
            try:
                return orig(b)
            except cg.Refusal as r:
                if "zip64" in r.detail:
                    return 0, 0, 0  # an empty archive: anything but the zip64 refusal
                raise
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("end_record", lax), "archives/zip64-cd-size-sentinel")


class F2VerdictFollowsContent(unittest.TestCase):
    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_selecting_by_extension(self):
        self.assertRedOn(Mutation("judged", lambda p, b: p.lower().endswith((".vrm", ".glb"))), "archives/gltf-prohibited")

    def test_names_and_magic_unchecked(self):
        self.assertRedOn(Mutation("name_matches_magic", lambda p, b: True), "archives/accessory-glb-renamed")

    def test_a_body_under_any_name(self):
        # two rules hold this golden (the body's suffix, and name/magic agreement); only both gone lets it in
        with Mutation("name_matches_magic", lambda p, b: True):
            self.assertRedOn(Mutation("BODY_EXT", ""), "archives/body-renamed-bin")

    def test_files_outside_parts_ignored(self):
        orig = cg.parts_of

        def lax(files, body, settings_dir=None, strict=True, pack=None, man=None):
            try:
                return orig(files, body, settings_dir, strict, pack, man=man)
            except cg.Refusal:
                return orig({p: b for p, b in files.items() if not p.endswith(".bin")}, body, settings_dir, strict,
                            pack, man=man)
        self.assertRedOn(Mutation("parts_of", lax), "archives/file-outside-parts")


class F3UnrecognisedIsUnknown(unittest.TestCase):
    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_unknown_licence_names_allowed(self):
        orig = cg._redistribution0
        self.assertRedOn(Mutation("_redistribution0", lambda m: "allowed" if orig(m) == "unknown" else orig(m)),
                         "archives/vrm0-licence-other")

    def test_unknown_permissions_allowed(self):
        lax = {k: dict(v) for k, v in cg.AVATAR.items()}
        lax["0.x"]["Friends"] = "allowed"
        lax["1.0"]["everyoneButCompetitors"] = "allowed"
        self.assertRedOn(Mutation("AVATAR", lax), "archives/vrm0-user-unrecognised", "archives/vrm1-avatar-unrecognised")

    def test_a_truthy_string(self):
        self.assertRedOn(Mutation("_redistribution1", lambda m: "allowed" if m.get("allowRedistribution") in (True, "true") else "prohibited"),
                         "archives/vrm1-redistribution-string")

    def test_cc_prefix_is_allowed(self):
        orig = cg._redistribution0
        self.assertRedOn(Mutation("_redistribution0", lambda m: "unknown" if m.get("licenseName") == "CC_BY_NC" else orig(m)),
                         "archives/model-vrm0-cc-by-nc")


class F17ParseBeforeEvaluate(unittest.TestCase):
    def test_short_circuit_evaluation(self):
        def lazy(version, rng):
            if not rng.strip():
                raise ValueError("empty")
            x = cg.semver_key(version)
            for part in rng.split(","):
                m = re.fullmatch(r"\s*(<=|>=|<|>|=)?\s*(\S+)\s*", part)
                op, v = (m.group(1) or "="), cg.semver_key(m.group(2))  # raises only when REACHED
                if not {"<=": x <= v, ">=": x >= v, "<": x < v, ">": x > v, "=": x == v}[op]:
                    return False
            return True
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("in_range", lazy), "scenario/unparseable-range-covers-all")


class F9EveryVerifyingKey(unittest.TestCase):
    def test_stopping_at_the_first_signature(self):
        def first_only(env, kind, doc, member, now):
            keys = cg.kind_keys_for(member, kind, now)
            digest = C.signing_digest(f"astra.{kind}.{doc}/1", env.get("signed"))
            for s in env.get("signatures") or []:
                for kid, pk in keys:
                    if C.verify(pk, digest, C.unb64(s["sig"]) or b""):
                        return {kid}, None
            return set(), "signature-invalid"
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("verified_by", first_only),
                                               "scenario/one-way-switch-dual-current-first")


class RetirementIsPerDocumentSchema(unittest.TestCase):
    """trust-kind-keys-v1.md §6 (design §11a.9): a `next` verification retires the kind's
    `current` key id per (kind, document schema), never per kind. The index and the withdrawn
    list are signed and served on separate schedules, so per-kind retirement would refuse a
    still-valid withdrawn list mid-rotation, and withdrawals must never go dark."""

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_retiring_per_kind(self):
        self.assertRedOn(Mutation("retirement_scope", lambda kind, doc: (kind, "*")),
                         "scenario/one-way-switch-index-leaves-withdrawn",
                         "scenario/one-way-switch-withdrawn-leaves-index")

    def test_never_retiring(self):
        self.assertRedOn(Mutation("retire_after", lambda *a, **k: None),
                         "scenario/one-way-switch-index-retires-index",
                         "scenario/one-way-switch-withdrawn-retires-withdrawn")

    def test_judging_every_sequence_file_as_an_index(self):
        # the runner this replaced verified every file under astra.<kind>.index/1
        self.assertRedOn(Mutation("sequence_doc", lambda path, kind: "index"),
                         "scenario/one-way-switch-index-leaves-withdrawn",
                         "scenario/one-way-switch-withdrawn-retires-withdrawn")

    def test_taking_the_schema_from_the_body(self):
        # D must be the verifier's domain constant: read from the body's `schema`, a withdrawn
        # list offered where an index is verified verifies, and retires withdrawn/1's current
        def from_body(path, kind):
            return cg.load_json(path)["signed"]["schema"].split(".")[2].split("/")[0]
        self.assertRedOn(Mutation("sequence_doc", from_body),
                         "scenario/one-way-switch-cross-schema-retires-nothing")


class F14StickyRowsAndCanonicalRanges(unittest.TestCase):
    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def _sticky(self, *, only_security=False, lift_wins=False, normalise=False):
        def run(sc, now, member):
            sticky, states, inst = {}, [], sc["installed"]
            for f in sc["sequence"]:
                env = cg.load_json(f)
                rows = {(r["id"], r["versions"], r["at"]): r for r in env["signed"]["rows"]
                        if not only_security or r["act"] == "security"}
                sticky.update(rows)
                for lift in env["signed"]["lifts"]:
                    k = (lift["id"], lift["versions"].replace(" ", "") if normalise else lift["versions"], lift["lifts_at"])
                    if lift_wins or k not in rows:
                        sticky.pop(k, None)
                live = [r for (i, v, _), r in sticky.items() if i == inst["id"] and cg.covers(inst["version"], v)]
                states.append("disarmed" if any(cg.client_effect(r) == "disarm" for r in live) else "blocked" if live else "armed")
            return states
        return run

    def test_only_security_rows_sticky(self):
        self.assertRedOn(Mutation("scenario_sticky", self._sticky(only_security=True)), "scenario/sticky-every-row")

    def test_a_lift_beating_its_row(self):
        self.assertRedOn(Mutation("scenario_sticky", self._sticky(lift_wins=True)), "scenario/sticky-every-row")

    def test_a_space_normalising_lift(self):
        self.assertRedOn(Mutation("scenario_sticky", self._sticky(normalise=True)), "scenario/sticky-every-row")

    def test_non_canonical_ranges_parsed(self):
        lax = re.compile(r".*")
        self.assertRedOn(Mutation("CANONICAL_RANGE", lax), "scenario/unparseable-range-covers-all")

    def test_lift_contradiction_checked_for_security_only(self):
        orig = cg.WITHDRAWN_RULES["lift-not-contradicted"]

        def sec_only(s, ctx):
            sec = {(r["id"], r["versions"], r["at"]) for r in s["rows"] if r["act"] == "security"}
            return all((l["id"], l["versions"], l["lifts_at"]) not in sec for l in s["lifts"])
        cg.WITHDRAWN_RULES["lift-not-contradicted"] = sec_only
        try:
            rc, out = run_quiet()
        finally:
            cg.WITHDRAWN_RULES["lift-not-contradicted"] = orig
        self.assertEqual(rc, 1)
        self.assertTrue(any("lift-contradicts-retired-row" in f for f in failed(out)), failed(out))


class F16NoGuttedCorpus(unittest.TestCase):
    def _vectors(self, mutate):
        orig = cg.load_json

        def load(rel):
            doc = orig(rel)
            if rel == "vectors.json":
                doc = copy.deepcopy(doc)
                mutate(doc)
            return doc
        return Mutation("load_json", load)

    def test_dropping_vectors(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, self._vectors(lambda d: d.update(archives=d["archives"][:3])),
            "every SHA256SUMS path is used by at least one vector", "the run made exactly")

    def test_dropping_a_check_but_keeping_every_file(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, self._vectors(lambda d: d["archives"][0].pop("parts")), "the run made exactly")

    def test_an_ingest_code_with_neither(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, self._vectors(lambda d: d["l1_only"].pop("E_CONTENT_QUOTA")),
            "every ingest code has a golden or an l1_only reason")

    def test_ignoring_revocation_windows(self):
        orig = cg.covers
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("ingest_command", lambda cmd, claim, served=None: _old_ingest(cmd, claim, served)),
            "commands/requires-window-unparseable", "commands/requires-rc-revoked-by-release-window")
        self.assertIs(cg.covers, orig)


def _old_ingest(cmd, claim, served):
    """The first draft: a plugin is usable if some listed version is not an exact revoked string."""
    got = cg.derive_command(cmd)
    if got["capabilities"] != sorted(claim["capabilities"]) or got["danger"] != claim["danger"]:
        raise cg.Refusal("E_COMMAND_CAPS_MISMATCH")
    ids = sorted(r["id"] for r in claim["requires"])
    if got["requires"] != ids:
        raise cg.Refusal("E_COMMAND_REQUIRES_MISMATCH")
    for pid in ids if served is not None else []:
        p = served.get(pid) or {"listed": []}
        if not [v for v in p["listed"] if v not in p.get("revoked", [])]:
            raise cg.Refusal("E_COMMAND_REQUIRES_UNLISTED")
    return got


class GlbClassByExtensions(unittest.TestCase):
    def test_classifying_by_name(self):
        # the mutation: anything NAMED .vrma is an animation, whatever it carries
        orig = cg.ingest_bundle

        def by_name(raw, ctx):
            with Mutation("glb_class", lambda b: "animation" if b"VRMC_vrm_animation" in b[:4096] else "other"):
                return orig(raw, ctx)
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("ingest_bundle", by_name), "archives/vrma-avatar-prohibited")

    def test_no_animation_exemption(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("glb_class", lambda b: "avatar" if b[:4] == cg.GLB_MAGIC else "other"), "archives/animset-vrma")


class PlainGlbOnlyInAvatarParts(unittest.TestCase):
    def test_judging_plain_glb_everywhere(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("gets_verdict", lambda cls, kind: cls != "animation"), "archives/animset-plain-glb")

    def test_never_judging_plain_glb(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("gets_verdict", lambda cls, kind: cls == "avatar"), "archives/character-plain-glb-accessory")


class R1LinksOnEveryNonDosHost(unittest.TestCase):
    def test_links_only_for_host_3(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("is_link", lambda made, ext: made >> 8 == 3 and (ext >> 16) & 0o170000 not in (0, 0o100000, 0o040000)),
            "archives/symlink-host-19", "archives/symlink-host-10")


class R2TruncatedGlb(unittest.TestCase):
    def test_reading_to_eof(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("glb_truncated", lambda raw: len(raw) < 20),
                                               "archives/vrm-chunk-past-eof")


class R3DuplicateKeysInEveryGlb(unittest.TestCase):
    def test_no_duplicate_check(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("has_duplicate_json", lambda b: False),
                                               "archives/accessory-duplicate-key", "archives/animset-glb-duplicate-key")


class R4SharedTextIds(unittest.TestCase):
    def test_the_old_text_id_pattern(self):
        orig = cg.schema

        def old_pattern(name):
            sch = copy.deepcopy(orig(name))
            cc = sch.get("$defs", {}).get("entry", {}).get("properties", {}).get("content_confirmed")
            if cc:
                cc["propertyNames"] = {"type": "string", "pattern": "^[a-z0-9][a-z0-9-]{0,63}$"}
            return sch
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("schema", old_pattern), "index/commands/content-confirmed-dotted-id")


class R5UpathInEitherHeader(unittest.TestCase):
    def test_upath_unchecked(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("UPATH_IDS", set()),
                                               "archives/upath-local-only", "archives/upath-extra")


class R6OneSettingsFile(unittest.TestCase):
    def test_any_toml_in_the_folder(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("is_settings", lambda p, d: bool(d) and p.rsplit("/", 1)[0] == d.rstrip("/") and p.endswith(".toml")),
            "archives/settings-second-toml")

    def test_settings_bytes_unparsed(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("check_settings", lambda files, d: None),
                                               "archives/settings-mp3-bytes")


class R7UrisDevicesAndFileDirectory(unittest.TestCase):
    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_uris_unchecked(self):
        self.assertRedOn(Mutation("uri_refusal", lambda p, b, files, roots: None),
                         "archives/glb-remote-uri", "archives/gltf-uri-escape")

    def test_the_old_device_list(self):
        self.assertRedOn(Mutation("DEVICE", re.compile(r"^(con|prn|aux|nul|com[0-9]|lpt[0-9])(\..*)?$", re.I)),
                         "archives/name-device-superscript", "archives/name-device-conin")

    def test_file_and_directory_unchecked(self):
        self.assertRedOn(Mutation("walk_zip", _swallowing(["a file and a directory at one path"])),
                         "archives/file-and-directory")

    def test_a_relative_uri_inside_the_part_is_allowed(self):
        raw = (cg.DATA / "archives/valid/animset-gltf-relative-uri.astrapack").read_bytes()
        # the zip-root pack has no VRM meta: a declared licence now always holds (ingest-v1.md §4.3)
        self.assertEqual(cg.ingest_bundle(raw, {"declared_licence": {"": "CC-BY-4.0"}})["verdict"], "held")


class PartRootRelativePaths(unittest.TestCase):
    """part-digest-v1.md §2 (agreed with astra-companion-5f): paths relative to the PART root,
    and a single-file part's one path is "". Each mutation restores one half of the old rule."""

    def test_bundle_root_paths(self):
        def bundle_root(label, files):
            pairs = sorted([[p, hashlib.sha256(b).hexdigest()] for p, b in files.items()], key=lambda x: x[0].encode())
            return hashlib.sha256(C.jcs(pairs)).hexdigest()
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("part_digest_of", bundle_root),
                                               "archives/character-with-pack part animations:animpacks/moves (2)")

    def test_a_single_file_part_keeping_its_name(self):
        orig = cg.part_digest_of

        def named(label, files):
            if len(files) == 1 and label in files:
                name = label.rsplit("/", 1)[-1]
                return hashlib.sha256(C.jcs([[name, hashlib.sha256(files[label]).hexdigest()]])).hexdigest()
            return orig(label, files)
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("part_digest_of", named),
                                               "archives/model-aiko part character:characters/aiko/body.vrm")


class S5TextGltfUnderAnotherName(unittest.TestCase):
    def test_gltf_decided_by_extension(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("is_gltf_json", lambda b: False),
                                               "archives/gltf-named-json-in-animset", "archives/gltf-named-json-accessory")


class UnreadableIsRefused(unittest.TestCase):
    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_unreadable_treated_as_plain(self):
        self.assertRedOn(Mutation("gltf_problem", lambda p, b: None),
                         "archives/glb-invalid-json", "archives/gltf-invalid-json", "archives/gltf-too-deep",
                         "archives/glb-json-over-16mib", "archives/gltf-over-16mib")

    def test_no_size_cap(self):
        self.assertRedOn(Mutation("MAX_GLTF_JSON", 1 << 40), "archives/glb-json-over-16mib", "archives/gltf-over-16mib")

    def test_no_depth_cap(self):
        self.assertRedOn(Mutation("MAX_JSON_DEPTH", 10**6), "archives/gltf-too-deep")

    def test_depth_cap_off_by_one(self):
        self.assertRedOn(Mutation("MAX_JSON_DEPTH", 127), "archives/animset-gltf-depth-128")


class B1GltfJsonTotal(unittest.TestCase):
    def test_no_archive_total(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("MAX_GLTF_JSON_TOTAL", 1 << 40), "archives/gltf-total-over-32mib")


class FoldKey(unittest.TestCase):
    def test_lowercase_only(self):
        RuleMutationsTurnTheRunRed.assertRedOn(
            self, Mutation("fold_key", lambda n: n.lower()),
            "archives/name-fold-long-s", "archives/name-fold-micro", "archives/name-fold-final-sigma",
            "archives/name-fold-dotless-i", "archives/name-fold-sharp-s")


class N1ByteOrderMarks(unittest.TestCase):
    def test_sniff_blind_to_a_utf8_bom(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("UTF8_BOM", b"\x00never\x00"), "archives/gltf-json-utf8-bom")

    def test_utf16_boms_allowed(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("UNICODE_BOMS", {}), "archives/gltf-json-utf16")

    def test_bom_refusal_on_every_entry(self):
        # the first draft: any entry led by a UTF-16/32 BOM, binary or not
        def every(p, b):
            return "a BOM" if any(b.startswith(m) for m in cg.UNICODE_BOMS) else None
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("bom_refusal", every), "archives/animset-gltf-bin-bom")

    def test_no_decoded_sniff(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("decoded_has_asset", lambda b, bom: False),
                                               "archives/gltf-utf16-dat")

    def test_a_bom_gltf_has_its_own_rule(self):
        # backed up by the unreadable rule (JSON cannot parse past a BOM), so its own mutation is not
        # red on the run; assert the rule itself, so deleting it is caught here
        b = (cg.DATA / "archives/hostile/gltf-with-bom.astrapack").read_bytes()
        files = cg.walk_zip(b)
        files.pop("\0order")
        self.assertIsNotNone(cg.bom_refusal("clips/plain.gltf", files["clips/plain.gltf"]))


class N2PercentEncoding(unittest.TestCase):
    """games round 3 item 4: % is legitimate glTF escaping (a space MUST be written %20), so the
    rule is "percent-decode exactly once, then judge the decoded path" -- never "no raw %"."""

    def test_percent_allowed(self):
        # the OLD blanket "no raw %" rule refused a uri every real glTF exporter can emit
        orig = cg._decode_gltf_uri

        def blanket_percent_forbidden(u):
            if "%" in u:
                raise ValueError("containing '%'")
            return orig(u)
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("_decode_gltf_uri", blanket_percent_forbidden),
                                               "archives/animset-gltf-percent-space")

    def test_decoding_is_still_needed(self):
        # skip the decode entirely (treat the uri as already-plain) and N2 reopens: this archive's
        # file is literally NAMED with the percent-escapes still in it, so an undecoded lookup finds it
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("_decode_gltf_uri", lambda u: u), "archives/pct")

    def test_space_round_trips(self):
        self.assertEqual(cg._decode_gltf_uri("Base%20Color.png"), "Base Color.png")

    def test_malformed_escape_is_refused(self):
        with self.assertRaises(ValueError):
            cg._decode_gltf_uri("%zz")

    def test_double_encoding_is_refused_rather_than_decoded_twice(self):
        # decoding twice would turn %252e%252e into "..", catchable by the existing ".." guard --
        # but decoding is only EVER done once, so a leftover % after that one pass is refused
        # outright instead, which is what actually stops it
        with self.assertRaises(ValueError):
            cg._decode_gltf_uri("%252e%252e")

    def test_raw_question_hash_backslash_still_forbidden(self):
        for bad in ("a?b", "a#b", "a\\b"):
            with self.assertRaises(ValueError):
                cg._decode_gltf_uri(bad)


class GamesRound3ShapeRefusals(unittest.TestCase):
    """astra-plugins-ops-42 ran the reference checker on games inputs and found three crashes/
    silent-skips; two more (percent-encoding, nested bundles) came out of the adversarial review
    of the fix. Each sub-test mutation-verifies its own fix: it breaks exactly the thing the fix
    added, confirms the corresponding golden flips, and `Mutation` restores the original after."""

    def test_manifest_not_object_is_refused_not_a_crash(self):
        # the exact crash astra-plugins-ops-42 hit: `[].get("format")` is AttributeError, not a
        # Refusal, so it must propagate out of `main()` uncaught -- never silently "red"
        with Mutation("require_manifest_is_object", lambda man: None):
            with self.assertRaises(AttributeError):
                run_quiet()

    def test_images_not_array_is_refused_not_a_crash(self):
        with Mutation("gltf_array_shape_refusal", lambda v, key: None):
            with self.assertRaises(TypeError):
                run_quiet()

    def test_images_as_object_golden_flips_without_the_shape_check(self):
        # the dict `{"0": {"uri": "https://..."}}` does not crash the OLD one-liner (`for x in
        # (g.get(k) or [])` iterates the dict's STRING keys, and `isinstance(x, dict)` quietly
        # skips each one) -- it just never looks at the external uri inside. Let a dict through
        # the shape check (so it reaches the per-element loop) without touching the int case (so
        # "images": 5 does not ALSO crash this mutation and pre-empt reaching this golden in the
        # same run)
        def let_dicts_through(v, key):
            return None if isinstance(v, (list, dict)) else f"{key} is a JSON {type(v).__name__}, not an array"
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("gltf_array_shape_refusal", let_dicts_through),
                                               "archives/gltf-images-object")

    def test_nested_bundle_is_refused_by_its_zip_signature(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("ZIP_SIGNATURES", ()),
                                               "archives/nested-astrachar-in-astrapack",
                                               "archives/nested-astrachar-renamed-dat")


class N8FoldTwice(unittest.TestCase):
    def test_one_round_trip(self):
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("FOLD_TWICE", False), "archives/name-fold-capital-sharp-s")

    def test_the_key_is_a_fixed_point(self):
        for a in ("\u017f", "s", "\u00b5", "\u03bc", "\u03c2", "\u03c3", "\u0131", "i", "k", "\u00df", "ss", "\u1e9e"):
            self.assertEqual(cg.fold_key(cg.fold_key(a)), cg.fold_key(a), repr(a))


class SniffOnTheTopLevelKey(unittest.TestCase):
    def test_sniff_needs_the_whole_file_to_parse(self):
        def full_parse(text):
            try:
                top = json.loads(text)
            except json.JSONDecodeError:
                return False
            return isinstance(top, dict) and "asset" in top
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("top_level_has_asset", full_parse), "archives/gltf-sniff-garbage")

    def test_the_scanner(self):
        f = cg.top_level_has_asset
        self.assertTrue(f('{"accessors":[{"asset":0}],"asset":{}}'))  # asset need not be first
        self.assertFalse(f('{"x":{"asset":1}}'))  # nested is not top-level
        self.assertFalse(f('{"x":"asset"}'))  # a value is not a key
        self.assertTrue(f('{"as\\u0073et":1, <garbage>'))  # an escaped key is the same key


class StepOrder(unittest.TestCase):
    def test_zip64_checked_after_the_step_3_checks(self):
        # the old shape: zip64 not a pre-pass, so an earlier entry's step-3 fault answers first
        orig = cg.walk_zip

        def late_zip64(b):
            with Mutation("zip64_prepass", lambda *a: None):
                try:
                    return orig(b)
                except cg.Refusal as r:
                    if r.code != "E_ZIP_END_RECORD":
                        raise
            return orig(b)
        RuleMutationsTurnTheRunRed.assertRedOn(self, Mutation("walk_zip", late_zip64), "archives/order-zip64-before-encrypted")


class ReasonCodes(unittest.TestCase):
    def test_a_code_cited_but_not_registered_is_caught(self):
        codes = cg.load_codes()
        self.assertIn("E_CONTENT_LICENCE_REFUSED", codes["ingest"])
        self.assertIn("requires-digest-mismatch", codes["client"])
        orig = cg.load_codes

        def without():
            c = copy.deepcopy(orig())
            del c["ingest"]["E_ZIP_HEADERS_INCONSISTENT"]
            return c
        with Mutation("load_codes", without):
            rc, out = run_quiet()
        self.assertEqual(rc, 1)
        self.assertTrue(any("cite is in reason-codes.yaml" in f for f in failed(out)), failed(out))


class GenDotPyIsZlibImplementationFree(unittest.TestCase):
    """testdata/content/gen.py must never again depend on which zlib the
    interpreter links — that dependency is exactly what turned content-spec
    red on master (#127/c596522: CI's stock zlib and every workstation's
    zlib-ng compress identical bytes differently, so `zlib.compressobj`
    output drifted from the committed goldens). `zlib.crc32` stays: a CRC is
    a pure function with one answer, unlike a compressor's chosen encoding."""

    FORBIDDEN = re.compile(
        r"\bzlib\.(compress|compressobj)\s*\(|\bzipfile\.ZIP_DEFLATED\b"
        r"|\bzipfile\.ZipFile\([^)]*compress_type\s*=\s*zipfile\.ZIP_DEFLATED",
        re.MULTILINE,
    )

    def _sources(self) -> dict[str, str]:
        gen_py = ROOT / "testdata/content/gen.py"
        out = {str(gen_py): gen_py.read_text()}
        # every module gen.py imports from tools/ (today: contentlite)
        for line in out[str(gen_py)].splitlines():
            m = re.match(r"\s*import\s+(\w+)\s+as\s+\w+", line) or re.match(r"\s*import\s+(\w+)\s*$", line)
            if not m:
                continue
            candidate = ROOT / "tools" / f"{m.group(1)}.py"
            if candidate.is_file():
                out[str(candidate)] = candidate.read_text()
        return out

    def test_no_implementation_dependent_compressor_call(self):
        hits = []
        for path, text in self._sources().items():
            for m in self.FORBIDDEN.finditer(text):
                hits.append(f"{path}: {m.group(0)!r}")
        self.assertEqual(hits, [], "zlib/zipfile DEFLATE call found: " + "; ".join(hits))

    def test_the_scan_itself_catches_a_reintroduced_call(self):
        # mutation-verify the guard above: a `zlib.compressobj` call in the
        # scanned text must be caught, not waved through by a loose regex.
        poisoned = "def deflate(b):\n    c = zlib.compressobj(9, zlib.DEFLATED, -15, 9)\n    return c.compress(b)\n"
        self.assertTrue(self.FORBIDDEN.search(poisoned), "the guard regex failed to catch a reintroduced zlib.compressobj call")
        poisoned2 = 'zipfile.ZipFile(buf, "w", compress_type=zipfile.ZIP_DEFLATED)'
        self.assertTrue(self.FORBIDDEN.search(poisoned2), "the guard regex failed to catch a reintroduced zipfile DEFLATED writer")


class EntrySourcesAreReadFromBytes(unittest.TestCase):
    """common-v1.md §3.1.2-§3.5 and animsets-index-v1.md §2.1: the entry members
    no author types in. Each mutation is a publisher that takes the member from
    somewhere other than the artefact's bytes, or a looser reading of the rule."""

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def test_a_texture_counted_as_a_clip(self):
        loose = {k: v + (".png", ".webp") for k, v in cg.CLIP_EXTS.items()}
        self.assertRedOn(Mutation("CLIP_EXTS", loose),
                         "archives/animset-no-clips", "archives/animset-gltf-percent-space clips and states")

    def test_an_animset_with_nothing_to_play_accepted(self):
        orig = cg.clip_files
        self.assertRedOn(Mutation("clip_files", lambda part, kind: orig(part, kind) or ["clips/none.fbx"]),
                         "archives/animset-no-clips")

    def test_the_gi_exemption_for_an_all_builtin_pack(self):
        """Four verdicts, read from the committed bytes: only a GI-embedded pack whose EVERY clip row is
        `builtin:` skips step 10's no-clip refusal."""
        arch = cg.DATA / "archives"
        in_gi = (arch / "valid/animset-builtin-only-in-gi.astrapack").read_bytes()
        mixed = (arch / "hostile/animset-builtin-and-missing-file-in-gi.astrapack").read_bytes()
        no_rows = (arch / "hostile/animset-no-clip-rows-in-gi.astrapack").read_bytes()
        lic = {"declared_licence": {"": "CC-BY-4.0"}}

        def code(raw, **ctx):
            try:
                return cg.ingest_bundle(raw, {**lic, **ctx})["verdict"]
            except cg.Refusal as r:
                return r.code
        self.assertEqual(code(in_gi, embedded_in_gi=True), "held")
        self.assertEqual(code(mixed, embedded_in_gi=True), "E_CONTENT_FORMAT")
        self.assertEqual(code(in_gi), "E_CONTENT_FORMAT", "standalone: the same bytes are refused")
        self.assertEqual(code(no_rows, embedded_in_gi=True), "E_CONTENT_FORMAT")

    def test_the_exemption_widened_to_any_builtin_row_or_to_standalone(self):
        orig = cg.all_clips_builtin
        any_row = lambda part: bool(orig(part)) or b"builtin:" in part.get("animpack.toml", b"")
        self.assertRedOn(Mutation("all_clips_builtin", any_row), "archives/animset-builtin-and-missing-file-in-gi")
        self.assertRedOn(Mutation("all_clips_builtin", lambda part: True), "archives/animset-no-clip-rows-in-gi")

    def test_states_taken_from_the_clip_stems_although_rows_are_declared(self):
        orig = cg.animset_states
        self.assertRedOn(
            Mutation("animset_states", lambda part, kind: orig({p: b for p, b in part.items() if p != "animpack.toml"}, kind)),
            "archives/animset-states-declared clips and states")

    def test_a_state_name_the_index_cannot_carry_let_through(self):
        self.assertRedOn(Mutation("STATE_NAME", re.compile(r"^.{1,32}$")), "archives/animset-states-declared clips and states")

    def test_the_golden_states_nobody_could_derive(self):
        # the entry this lane found: `states: ["idle", "wave"]` over clips/a.fbx and clips/b.fbx
        env = cg.load_json("index/animsets/valid.json")
        e = env["signed"]["entries"][0]
        raw = (cg.DATA / "archives/valid/animset-wave.astrapack").read_bytes()
        ctx = {"declared_licence": {"": "CC-BY-4.0"}}
        self.assertEqual(cg.facts_differ(e, cg.entry_facts("animsets", raw, e, ctx), ["clips", "states"]), [])
        old = dict(e, states=["idle", "wave"])
        self.assertTrue(cg.facts_differ(old, cg.entry_facts("animsets", raw, old, ctx), ["states"]))

    def test_credits_invented_for_a_file_that_declares_none(self):
        self.assertRedOn(Mutation("character_credits", lambda man: [{"name": "someone", "role": "author", "url": None}]),
                         "index/characters/no-thumbnail: aiko")

    def test_the_manifests_notes_copied_as_a_second_credit(self):
        orig = cg.character_credits
        self.assertRedOn(
            Mutation("character_credits", lambda man: orig(man) + [{"name": man["credits"]["notes"], "role": "notes", "url": None}]
                     if man.get("credits") else orig(man)),
            "index/characters/thumb-and-credit: aiko")

    def test_a_credit_is_one_author_row_with_an_https_url_or_none(self):
        row = lambda **c: cg.character_credits({"credits": c})  # noqa: E731
        self.assertEqual(row(author="A", url="https://example.invalid/a"),
                         [{"name": "A", "role": "author", "url": "https://example.invalid/a"}])
        self.assertEqual(row(author="A", url="http://example.invalid/a"), [{"name": "A", "role": "author", "url": None}])
        self.assertEqual(row(author="A", license="MIT", notes="n"), [{"name": "A", "role": "author", "url": None}])
        self.assertEqual(row(author="A" * 129), [])  # published as written or not at all
        self.assertEqual(row(author=""), [])
        self.assertEqual(row(url="https://example.invalid/a"), [])
        self.assertEqual(cg.character_credits({"credits": ["A"]}), [])
        self.assertEqual(cg.character_credits({}), [])

    def test_a_character_without_a_picture_in_her_bundle_may_still_list_the_uploaded_previews_reencoding(self):
        # the old rule put back: "a character with no usable thumb.png MUST omit the member". Her first source is
        # the author's upload, outside the bundle, which the checker cannot see
        orig = cg.character_thumbnail_fact
        self.assertRedOn(Mutation("character_thumbnail_fact", lambda files: orig(files) if cg.THUMB_PATH in files else None),
                         "index/characters/uploaded-preview: aiko")

    def test_a_thumbnail_dropped_although_the_file_carries_one(self):
        self.assertRedOn(Mutation("character_thumbnail_fact", lambda files: None), "index/characters/thumb-and-credit: aiko")

    def test_a_checker_that_lets_her_raw_thumb_png_through(self):
        # `thumb-raw-bytes` lists her thumb.png's own bytes and must be refused; a checker that holds no source to
        # refuse (any listing passes) leaves that golden's derivation green, so the run turns red on it
        self.assertRedOn(Mutation("character_thumbnail_fact", lambda files: cg.ReEncodingOf(None)),
                         "index/characters/thumb-raw-bytes: aiko")

    def test_the_source_is_the_root_png_within_the_cap_or_there_is_none(self):
        png = cg.PNG_MAGIC + b"x"
        none = cg.ReEncodingOf(None)  # no source to refuse; the upload may still stand behind a listing
        self.assertEqual(cg.character_thumbnail_fact({"thumb.png": png}), cg.ReEncodingOf(hashlib.sha256(png).hexdigest()))
        self.assertEqual(cg.character_thumbnail_fact({"characters/aiko/thumb.png": png}), none)  # the path decides
        self.assertEqual(cg.character_thumbnail_fact({"thumb.png": b"RIFF....WEBP"}), none)  # a name and its content agree
        self.assertEqual(cg.character_thumbnail_fact({"thumb.png": cg.PNG_MAGIC + b"\0" * cg.MAX_THUMB}), none)
        self.assertNotEqual(cg.character_thumbnail_fact(
            {"thumb.png": cg.PNG_MAGIC + b"\0" * (cg.MAX_THUMB - len(cg.PNG_MAGIC))}), none)

    def test_her_thumbnail_may_be_listed_or_omitted_but_never_the_files_own_bytes(self):
        raw = cg.load_json("index/characters/thumb-raw-bytes.json")["signed"]["entries"][0]
        good = cg.load_json("index/characters/thumb-and-credit.json")["signed"]["entries"][0]
        bundle = (cg.DATA / "archives/valid/character-thumb-credits.astrachar").read_bytes()
        ctx = {"item_licence": "CC0-1.0", "declared_licence": {"thumb.png": "CC-BY-4.0"}}

        def differ(entry):
            return cg.facts_differ(entry, cg.entry_facts("characters", bundle, entry, ctx), ["thumbnail"])
        self.assertEqual(differ(good), [], "the re-encoding is listed")
        self.assertEqual(differ({k: v for k, v in good.items() if k != "thumbnail"}), [], "or the member is left out")
        self.assertTrue(differ(raw), "her thumb.png's own bytes are never her thumbnail")
        # a character with no thumb.png in her bundle may still list a thumbnail: her first source is the author's
        # upload, which the checker cannot see (`index/characters/uploaded-preview`)
        plain = (cg.DATA / "archives/valid/character-aiko.astrachar").read_bytes()
        up = cg.load_json("index/characters/uploaded-preview.json")["signed"]["entries"][0]
        self.assertTrue(up["thumbnail"])
        self.assertEqual(cg.facts_differ(up, cg.entry_facts("characters", plain, up, {"item_licence": "CC-BY-4.0"}), ["thumbnail"]), [])
        # ...but never her thumb.png's own bytes, when she has one
        self.assertTrue(differ(dict(good, thumbnail={"sha256": hashlib.sha256(cg.read_bundle(bundle)[0]["thumb.png"]).hexdigest(),
                                                    "size": len(cg.read_bundle(bundle)[0]["thumb.png"])})))

    def test_a_min_astra_the_page_does_not_print(self):
        table = {**cg.MIN_ASTRA, "animsets": {("astra.animpack", "1"): "0.3.0"}}
        self.assertRedOn(Mutation("MIN_ASTRA", table),
                         "animsets-index-v1.md prints the min_astra table", "index/animsets/no-thumbnail: wave-set")

    def test_a_command_published_with_no_licence_of_its_own(self):
        self.assertRedOn(Mutation("ITEM_LICENCE_KINDS", {"character"}), "declared-licence item: a command with none")

    def test_a_characters_licence_is_hers_not_her_pictures(self):
        env = cg.load_json("index/characters/thumb-and-credit.json")
        e = env["signed"]["entries"][0]
        raw = (cg.DATA / "archives/valid/character-thumb-credits.astrachar").read_bytes()
        ctx = {"item_licence": "CC0-1.0", "declared_licence": {"thumb.png": "CC-BY-4.0"}}
        self.assertEqual(cg.facts_differ(e, cg.entry_facts("characters", raw, e, ctx), ["licence"]), [])
        part_licence = dict(e, licence=cg.declared_licence_object("CC-BY-4.0"))
        self.assertTrue(cg.facts_differ(part_licence, cg.entry_facts("characters", raw, part_licence, ctx), ["licence"]))

    def test_a_vrm_licence_url_is_https_or_null(self):
        gen_spec = importlib.util.spec_from_file_location("gendotpy_for_sources", ROOT / "testdata/content/gen.py")
        gen = importlib.util.module_from_spec(gen_spec)
        gen_spec.loader.exec_module(gen)
        self.assertEqual(cg.vrm_licence_url(gen.vrm1(gen.VRM1_ALLOWED), "vrm1"), "https://vrm.dev/licenses/1.0/")
        self.assertIsNone(cg.vrm_licence_url(gen.vrm1(dict(gen.VRM1_ALLOWED, licenseUrl="http://vrm.dev/licenses/1.0/")), "vrm1"))
        self.assertIsNone(cg.vrm_licence_url(gen.vrm1({k: v for k, v in gen.VRM1_ALLOWED.items() if k != "licenseUrl"}), "vrm1"))
        # 0.x keeps its URL under another name, and 1.0's key means nothing there
        v0 = gen.vrm_both(dict(gen.VRM0_ALLOWED, otherLicenseUrl="https://example.invalid/l", licenseUrl="https://wrong.invalid/"),
                          gen.VRM1_ALLOWED)
        self.assertEqual(cg.vrm_licence_url(v0, "vrm0"), "https://example.invalid/l")

    def test_dropping_the_vrm_spdx_rule(self):
        rules = {k: v for k, v in cg.INDEX_RULES.items() if k != "licence-vrm-spdx"}
        self.assertRedOn(Mutation("INDEX_RULES", rules), "index/models/licence-vrm-spdx")

    def _with_schema(self, name, change, *names):
        sch = cg.schema(name)
        saved = copy.deepcopy(sch)
        try:
            change(sch["$defs"]["entry"])
            rc, out = run_quiet()
        finally:
            sch.clear()
            sch.update(saved)
        self.assertEqual(rc, 1)
        got = failed(out)
        for n in names:
            self.assertTrue(any(n in f for f in got), f"{n} did not fail; failed: {got}")

    def test_a_schema_that_still_requires_a_thumbnail(self):
        self._with_schema("commands-index-v1.schema.json", lambda e: e["required"].append("thumbnail"),
                          "index/commands/no-thumbnail")

    def test_a_schema_that_takes_null_for_absent(self):
        self._with_schema("commands-index-v1.schema.json", lambda e: e["properties"].update(thumbnail={}),
                          "index/commands/thumbnail-null")

    def test_a_pack_listed_without_its_thumbnail(self):
        self._with_schema("packs-index-v1.schema.json", lambda e: e["required"].remove("thumbnail"),
                          "index/packs/no-thumbnail")

    def test_a_publisher_that_serves_a_pin_to_nothing(self):
        self.assertRedOn(Mutation("scenario_pins_listed", lambda sc, now, member: "accept"),
                         "scenario/pins-pack-unlisted", "scenario/pins-character-unlisted")


def _gen_module():
    spec = importlib.util.spec_from_file_location("gendotpy_for_thumbnails", ROOT / "testdata/content/gen.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class ModelThumbnailIsAReEncoding(unittest.TestCase):
    """common-v1.md §3.3.1: a model's thumbnail is the publisher's re-encoding of, first, the preview its
    author uploaded with the version and, second, the picture its VRM meta names through a `bufferView`.
    The checker cannot re-encode and cannot see an upload, so it holds two things: whatever the body, the
    member may be there or not; and it is never the VRM meta's picture's own bytes."""

    @classmethod
    def setUpClass(cls):
        cls.gen = _gen_module()
        cls.bundle = (cg.DATA / "archives/valid/model-vrm-thumbnail.astrachar").read_bytes()
        cls.plain_bundle = (cg.DATA / "archives/valid/model-aiko.astrachar").read_bytes()
        cls.entry = cg.load_json("index/models/vrm-thumbnail.json")["signed"]["entries"][0]

    def assertRedOn(self, mutation, *names):
        RuleMutationsTurnTheRunRed.assertRedOn(self, mutation, *names)

    def differ(self, raw, entry, kind_format="astra.character"):
        e = dict(entry, format=kind_format)
        return cg.facts_differ(e, cg.entry_facts("models", raw, e, {"members": ["thumbnail"]}), ["thumbnail"])

    def bare(self, vrm, **over):
        return self.differ(vrm, dict({"licence": {"spec": "vrm1"}}, **over), kind_format="vrm")

    def picture_glb(self, gltf_over=None, meta=None, drop=(), drop_meta=()):
        """A 1.0 VRM whose meta names image 0 in a bufferView, then ONE change to that."""
        gen = self.gen
        pic = gen.VRM_PICTURE
        g = {"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(pic)}],
             "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": len(pic)}],
             "images": [{"bufferView": 0, "mimeType": "image/png"}],
             "extensions": {"VRMC_vrm": {"specVersion": "1.0", "meta": {
                 k: v for k, v in {**gen.VRM1_ALLOWED, "thumbnailImage": 0, **(meta or {})}.items() if k not in drop_meta}}}}
        g.update(gltf_over or {})
        for k in drop:
            g.pop(k)
        return gen.glb_bin(g, pic) if "buffers" in g else gen.glb(g)

    # -- the source resolves, or the member is absent ---------------------------------------
    def test_the_golden_resolves_to_the_pictures_bytes(self):
        self.assertEqual(cg.vrm_meta_picture(self.gen.PICTURE_BODY), self.gen.VRM_PICTURE)
        self.assertEqual(cg.vrm_meta_picture(self.picture_glb()), self.gen.VRM_PICTURE)  # the helper's control

    def test_a_body_with_a_source_may_list_the_reencoding_or_omit_it(self):
        self.assertEqual(self.entry["thumbnail"], self.gen.VRM_THUMBNAIL)
        self.assertEqual(self.differ(self.bundle, self.entry), [])
        self.assertEqual(self.differ(self.bundle, {k: v for k, v in self.entry.items() if k != "thumbnail"}), [])
        self.assertEqual(self.bare(self.gen.PICTURE_BODY, thumbnail=self.gen.VRM_THUMBNAIL), [])  # format: vrm
        self.assertEqual(self.bare(self.gen.PICTURE_BODY), [])

    def test_a_body_with_no_source_may_still_list_the_uploaded_previews_reencoding(self):
        # the first source is the author's upload, outside the artefact, which the checker cannot see
        gen = self.gen
        listed = dict(self.entry, thumbnail=gen.PREVIEW_THUMBNAIL)
        self.assertEqual(self.differ(self.plain_bundle, listed), [], "model-aiko's VRM names no picture")
        self.assertEqual(self.differ(self.plain_bundle, {k: v for k, v in listed.items() if k != "thumbnail"}), [])
        self.assertEqual(self.bare(gen.vrm1(gen.VRM1_ALLOWED), thumbnail=gen.PREVIEW_THUMBNAIL), [])
        self.assertEqual(self.bare(gen.vrm1(gen.VRM1_ALLOWED)), [])
        # the golden for it, and the old rule ("a body without a readable picture MUST omit it") put back
        self.assertEqual(cg.load_json("index/models/uploaded-preview.json")["signed"]["entries"][0]["thumbnail"],
                         gen.PREVIEW_THUMBNAIL)
        orig = cg.model_thumbnail_fact
        self.assertRedOn(Mutation("model_thumbnail_fact",
                                  lambda body: orig(body) if cg.vrm_meta_picture(body) is not None else None),
                         "index/models/uploaded-preview: aiko-body")

    def test_a_source_given_by_uri_is_no_source(self):
        gen = self.gen
        data = {"uri": "data:image/png;base64," + "iVBORw0KGgo="}
        for image in (data, {"uri": "pic.png"}, {"uri": "https://example.invalid/p.png"}, dict(data, bufferView=0)):
            v = self.picture_glb({"images": [image]})
            self.assertIsNone(cg.vrm_meta_picture(v), image)
            self.assertEqual(self.bare(v, thumbnail=gen.VRM_THUMBNAIL), [], f"no source: an upload's re-encoding may be listed ({image})")
            self.assertEqual(self.bare(v), [], "absent is what it is, never a refusal")

    def test_an_index_out_of_range_or_a_member_missing_is_no_source(self):
        gen = self.gen
        for name, meta in (("past the end", {"thumbnailImage": 1}), ("negative", {"thumbnailImage": -1}),
                           ("a bool (False is 0)", {"thumbnailImage": False}), ("a string", {"thumbnailImage": "0"}),
                           ("a float", {"thumbnailImage": 0.0}), ("null", {"thumbnailImage": None})):
            v = self.picture_glb(meta=meta)
            self.assertIsNone(cg.vrm_meta_picture(v), name)
            self.assertEqual(self.bare(v, thumbnail=gen.VRM_THUMBNAIL), [], name)
        self.assertIsNone(cg.vrm_meta_picture(self.picture_glb(drop_meta=("thumbnailImage",))))  # no such member
        self.assertIsNone(cg.vrm_meta_picture(self.picture_glb(drop=("images",))))  # an array that is not there
        self.assertIsNone(cg.vrm_meta_picture(self.picture_glb({"images": {"0": {"bufferView": 0}}})))  # not an array
        self.assertIsNone(cg.vrm_meta_picture(self.picture_glb({"extensions": {"VRMC_vrm": {"meta": "x"}}})))  # no meta

    def test_a_view_that_does_not_resolve_in_the_binary_chunk_is_no_source(self):
        gen = self.gen
        n = len(gen.VRM_PICTURE)
        view = lambda **o: {"bufferViews": [dict({"buffer": 0, "byteOffset": 0, "byteLength": n}, **o)]}  # noqa: E731
        for name, over in (("no such view", {"images": [{"bufferView": 1}]}), ("zero length", view(byteLength=0)),
                           ("runs past the chunk", view(byteLength=n + 8)), ("starts past it", view(byteOffset=n)),
                           ("another buffer", view(buffer=1)), ("buffer is a bool", view(buffer=False)),
                           ("negative offset", view(byteOffset=-1)), ("float length", view(byteLength=float(n))),
                           ("buffer 0 has a uri", {"buffers": [{"byteLength": n, "uri": "x.bin"}]})):
            v = self.picture_glb(over)
            self.assertIsNone(cg.vrm_meta_picture(v), name)
            self.assertEqual(self.bare(v, thumbnail=gen.VRM_THUMBNAIL), [], name)
        # no binary chunk at all: a JSON-only GLB whose view names bytes that are not there
        no_chunk = {"asset": {"version": "2.0"}, "buffers": [{"byteLength": n}], "images": [{"bufferView": 0}],
                    "bufferViews": [{"buffer": 0, "byteLength": n}],
                    "extensions": {"VRMC_vrm": {"specVersion": "1.0", "meta": dict(gen.VRM1_ALLOWED, thumbnailImage=0)}}}
        self.assertIsNone(cg.vrm_meta_picture(gen.glb(no_chunk)))
        # a second chunk that is not `BIN\0`
        good = self.picture_glb()
        self.assertIsNone(cg.vrm_meta_picture(good.replace(b"BIN\0", b"XYZ\0")))
        # a binary chunk longer than the file
        self.assertIsNone(cg.vrm_meta_picture(good[:-8]))

    def test_a_view_at_an_offset_is_read_from_there(self):
        gen = self.gen
        pic = gen.VRM_PICTURE
        v = gen.glb_bin({"asset": {"version": "2.0"}, "buffers": [{"byteLength": 4 + len(pic)}],
                         "bufferViews": [{"buffer": 0, "byteLength": 4}, {"buffer": 0, "byteOffset": 4, "byteLength": len(pic)}],
                         "images": [{"bufferView": 1}],
                         "extensions": {"VRMC_vrm": {"specVersion": "1.0", "meta": dict(gen.VRM1_ALLOWED, thumbnailImage=0)}}},
                        b"JUNK" + pic)
        self.assertEqual(cg.vrm_meta_picture(v), pic)

    def test_vrm0_names_it_through_a_texture(self):
        gen = self.gen
        pic = gen.VRM_PICTURE

        def vrm0(texture, textures=({"source": 0},), **over):
            g = {"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(pic)}],
                 "bufferViews": [{"buffer": 0, "byteLength": len(pic)}], "images": [{"bufferView": 0}],
                 "textures": list(textures),
                 "extensions": {"VRM": {"meta": dict(gen.VRM0_ALLOWED, texture=texture)}}}
            g.update(over)
            return gen.glb_bin(g, pic)

        self.assertEqual(cg.vrm_meta_picture(vrm0(0)), pic)
        self.assertEqual(self.bare(vrm0(0), thumbnail=gen.VRM_THUMBNAIL, licence={"spec": "vrm0"}), [])
        for name, v in (("texture -1 (UniVRM's `none`)", vrm0(-1)), ("past the end", vrm0(1)),
                        ("its source past the end", vrm0(0, textures=({"source": 1},))),
                        ("a texture without a source", vrm0(0, textures=({},))),
                        ("a source that is a bool", vrm0(0, textures=({"source": True},))),
                        ("an image by uri", vrm0(0, images=[{"uri": "data:image/png;base64,AA=="}]))):
            self.assertIsNone(cg.vrm_meta_picture(v), name)
        # 0.x's `texture` means nothing in a 1.0 meta, and 1.0's `thumbnailImage` nothing in a 0.x one
        wrong = gen.glb_bin({"asset": {"version": "2.0"}, "buffers": [{"byteLength": len(pic)}],
                             "bufferViews": [{"buffer": 0, "byteLength": len(pic)}], "images": [{"bufferView": 0}],
                             "textures": [{"source": 0}],
                             "extensions": {"VRM": {"meta": dict(gen.VRM0_ALLOWED, thumbnailImage=0)}}}, pic)
        self.assertIsNone(cg.vrm_meta_picture(wrong))

    def test_a_body_with_both_metas_is_read_1_0_first(self):
        gen = self.gen
        pic = gen.VRM_PICTURE
        both = lambda m1: gen.glb_bin({  # noqa: E731
            "asset": {"version": "2.0"}, "buffers": [{"byteLength": len(pic)}],
            "bufferViews": [{"buffer": 0, "byteLength": len(pic)}], "images": [{"bufferView": 0}],
            "textures": [{"source": 0}], "extensions": {
                "VRM": {"meta": dict(gen.VRM0_ALLOWED, texture=0)}, "VRMC_vrm": {"specVersion": "1.0", "meta": m1}}}, pic)
        self.assertEqual(cg.vrm_meta_picture(both(dict(gen.VRM1_ALLOWED, thumbnailImage=0))), pic)
        self.assertIsNone(cg.vrm_meta_picture(both(gen.VRM1_ALLOWED)), "a 1.0 meta without a picture is the answer: none")

    def test_the_pictures_own_bytes_are_never_the_thumbnail(self):
        gen = self.gen
        raw_listed = dict(self.entry, thumbnail={"sha256": gen.sha(gen.VRM_PICTURE), "size": len(gen.VRM_PICTURE)})
        self.assertTrue(self.differ(self.bundle, raw_listed))
        self.assertTrue(self.bare(gen.PICTURE_BODY, thumbnail=raw_listed["thumbnail"]))

    def test_the_schema_holds_the_one_mib_cap_and_the_member_is_not_required(self):
        gen = self.gen
        env = cg.load_json("index/models/vrm-thumbnail.json")
        sch = cg.schema("models-index-v1.schema.json")
        self.assertTrue(cg.schema_ok(env, sch)[0])
        for size, ok in ((cg.MAX_THUMB, True), (cg.MAX_THUMB + 1, False), (0, False)):
            e = copy.deepcopy(env)
            e["signed"]["entries"][0]["thumbnail"] = {"sha256": gen.sha(b"x"), "size": size}
            self.assertEqual(cg.schema_ok(e, sch)[0], ok, size)

    # -- the whole run ------------------------------------------------------------------------
    def test_a_publisher_that_lists_the_raw_picture(self):
        gen = self.gen
        env_pic = {"sha256": gen.sha(gen.VRM_PICTURE), "size": len(gen.VRM_PICTURE)}
        orig = cg.load_json

        def load(rel, *a, **kw):
            doc = orig(rel, *a, **kw)
            if rel == "index/models/vrm-thumbnail.json":
                doc = copy.deepcopy(doc)
                doc["signed"]["entries"][0]["thumbnail"] = env_pic
            return doc
        self.assertRedOn(Mutation("load_json", load), "index/models/vrm-thumbnail: aiko-body")


class GenDeflateRoundTrips(unittest.TestCase):
    """gen.py's own `deflate()` round-trips through the real `zlib.decompress`
    (not its own inverse) and matches a fixed vector — see gen.py's
    `_self_test_deflate`, which also runs on every `gen.py` invocation."""

    def setUp(self):
        gen_spec = importlib.util.spec_from_file_location("gendotpy_for_test", ROOT / "testdata/content/gen.py")
        self.gen = importlib.util.module_from_spec(gen_spec)
        gen_spec.loader.exec_module(self.gen)

    def test_round_trips_varied_inputs(self):
        import zlib as _zlib
        for sample in (b"", b"x", b"\x00" * 1024 * 1024, bytes(range(256)) * 7, b"abcabcabcabc" * 30):
            comp = self.gen.deflate(sample)
            self.assertEqual(_zlib.decompress(comp, -15), sample)

    def test_fixed_vector_is_pinned(self):
        self.assertEqual(self.gen.deflate(self.gen._VECTOR_INPUT).hex(), self.gen._VECTOR_OUTPUT_HEX)

    def test_ratio_bomb_input_exceeds_the_100_to_1_guard(self):
        # the golden this encoder exists to keep buildable: 1 MiB of zeros,
        # deflated well past MAX_RATIO (100) so E_ARCHIVE_RATIO still fires
        comp = self.gen.deflate(b"\x00" * (1024 * 1024))
        self.assertGreater(len(b"\x00" * (1024 * 1024)), 100 * len(comp))


if __name__ == "__main__":
    unittest.main()
