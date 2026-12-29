import { test } from "node:test";
import assert from "node:assert/strict";
import { mkdtemp, mkdir, writeFile, rm, symlink } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { discoverSkills } from "./skills.mjs";
const NL = String.fromCharCode(10);
const skill = name => ["---", "name: " + name, "description: A test workflow.", "---", "Workflow body."].join(NL);

test("discovers added skills and updated contents without a hardcoded catalog", async () => {
  const root = await mkdtemp(join(tmpdir(), "ruforma-skills-"));
  try {
    await mkdir(join(root, "first"));
    await writeFile(join(root, "first", "SKILL.md"), skill("first"));
    assert.deepEqual(Object.keys(await discoverSkills(root)), ["first"]);
    await mkdir(join(root, "second"));
    await writeFile(join(root, "second", "SKILL.md"), skill("second"));
    await writeFile(join(root, "first", "SKILL.md"), skill("first") + NL + "Updated.");
    const found = await discoverSkills(root);
    assert.deepEqual(Object.keys(found), ["first", "second"]);
    assert.ok(found.first.content.endsWith("Updated."));
    await symlink(join(root, "first"), join(root, "linked"));
    assert.equal(Object.keys(await discoverSkills(root)).length, 2);
    await writeFile(join(root, "second", "SKILL.md"), skill("wrong-name"));
    await assert.rejects(discoverSkills(root), /matching name/);
  } finally { await rm(root, { recursive: true, force: true }); }
});
