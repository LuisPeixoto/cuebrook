// Installs what was just built, the way a person would, and lets the installed app measure itself and remember its settings.
// It changes the computer it runs on, so it is meant for the pipeline. On macOS it only uses a temporary folder.
// Usage: node scripts/install-check.mjs <folder with the bundles>
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const bundles = resolve(process.argv[2] ?? "");
const scripts = fileURLToPath(new URL(".", import.meta.url));
const find = (kind, ending) => {
  const folder = join(bundles, kind);
  const name = existsSync(folder) && readdirSync(folder).find((file) => file.endsWith(ending));
  if (!name) throw new Error(`There is no ${ending} in ${folder}`);
  return join(folder, name);
};
const run = (program, ...args) => execFileSync(program, args, { stdio: "inherit" });

let failed = 0;
function check(name, program, env = {}) {
  if (!existsSync(program)) {
    failed += 1;
    return console.log(`FAIL ${name}: it did not install ${program}`);
  }
  for (const script of ["launch-check.mjs", "restart-check.mjs"]) {
    const { status, stdout } = spawnSync(process.execPath, [join(scripts, script), program], {
      env: { ...process.env, ...env },
      encoding: "utf8",
    });
    if (status !== 0) failed += 1;
    console.log(`${status === 0 ? "ok  " : "FAIL"} ${name}, ${script}`);
    if (status !== 0) console.log(stdout);
  }
}

const systems = {
  darwin() {
    const place = mkdtempSync(join(tmpdir(), "cuebrook-install-"));
    const disk = join(place, "disk");
    run("hdiutil", "attach", find("dmg", ".dmg"), "-nobrowse", "-quiet", "-mountpoint", disk);
    try {
      run("cp", "-R", join(disk, "Cuebrook.app"), place);
    } finally {
      run("hdiutil", "detach", disk, "-quiet");
    }
    const app = join(place, "Cuebrook.app");
    run("codesign", "--verify", "--deep", "--strict", app);
    check("dmg", join(app, "Contents/MacOS/cuebrook"));
    rmSync(place, { recursive: true, force: true });
  },
  linux() {
    run("sudo", "apt-get", "install", "-y", find("deb", ".deb"));
    check("deb", "/usr/bin/cuebrook");
    run("sudo", "apt-get", "remove", "-y", "cuebrook");
    const image = find("appimage", ".AppImage");
    run("chmod", "+x", image);
    check("AppImage", image, { APPIMAGE_EXTRACT_AND_RUN: "1" });
  },
  win32() {
    run(find("nsis", ".exe"), "/S");
    const own = join(process.env.LOCALAPPDATA, "Cuebrook");
    check("exe", join(own, "cuebrook.exe"));
    run(join(own, "uninstall.exe"), "/S");
    run("msiexec", "/i", find("msi", ".msi"), "/qn", "/norestart");
    check("msi", join(process.env.ProgramFiles, "Cuebrook", "cuebrook.exe"));
  },
};
systems[process.platform]();
process.exit(failed ? 1 : 0);
