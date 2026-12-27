// Installs what was just built, the way a person would, and lets the installed app measure itself and remember its settings.
// It changes the computer it runs on, so it is meant for the pipeline. On macOS it only uses a temporary folder.
// Usage: node scripts/install-check.mjs <folder with the bundles>
import { execFileSync, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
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
  for (const script of ["launch-check.mjs", "restart-check.mjs", "import-check.mjs", "transcribe-check.mjs"]) {
    const { status, stdout } = spawnSync(process.execPath, [join(scripts, script), program], {
      env: { ...process.env, ...env },
      encoding: "utf8",
    });
    if (status !== 0) failed += 1;
    console.log(`${status === 0 ? "ok  " : "FAIL"} ${name}, ${script}`);
    if (status !== 0) console.log(stdout);
  }
}

/** The programs that come beside the app are only proved here: in the folder where the app is built, all of them are there anyway. */
function extended(name, program) {
  const folder = join(scripts, "../../../plugins/dist");
  const plugin = existsSync(folder) && readdirSync(folder).find((file) => file.startsWith("final-cut-"));
  if (!plugin) {
    failed += 1;
    return console.log(`FAIL ${name}: there is no plugin to try. Run tools/build-plugins.sh`);
  }
  const list = [join(scripts, "extend-check.mjs"), program, join(folder, plugin)];
  const { status, stdout } = spawnSync(process.execPath, list, { encoding: "utf8" });
  if (status !== 0) failed += 1;
  console.log(`${status === 0 ? "ok  " : "FAIL"} ${name}, a plugin, the command, the local API and the watched folder`);
  if (status !== 0) console.log(stdout);
}

/** It finds a new version, puts it in its place, and leaves. On Windows the installer does the two things. */
function updates(name, app) {
  const { status, stdout } = spawnSync(process.execPath, [join(scripts, "update-check.mjs"), app], {
    encoding: "utf8",
  });
  if (status !== 0) failed += 1;
  console.log(`${status === 0 ? "ok  " : "FAIL"} ${name}, update and uninstall`);
  if (status !== 0) console.log(stdout);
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
    extended("dmg", join(app, "Contents/MacOS/cuebrook"));
    updates("dmg", app);
    rmSync(place, { recursive: true, force: true });
  },
  linux() {
    run("sudo", "apt-get", "install", "-y", find("deb", ".deb"));
    check("deb", "/usr/bin/cuebrook");
    // An AppImage has no command for the terminal, so it is not asked for one.
    extended("deb", "/usr/bin/cuebrook");
    updates("AppImage", "/usr/bin/cuebrook");
    run("sudo", "apt-get", "remove", "-y", "cuebrook");
    const image = find("appimage", ".AppImage");
    run("chmod", "+x", image);
    check("AppImage", image, { APPIMAGE_EXTRACT_AND_RUN: "1" });
  },
  win32() {
    // Both installers keep the chosen folder in the same place of the registry, so each one leaves before the other arrives.
    const own = join(process.env.LOCALAPPDATA, "Cuebrook");
    const shared = join(process.env.ProgramFiles, "Cuebrook");
    const where = () => {
      const folder = [shared, own].find((path) => existsSync(join(path, "cuebrook.exe")));
      console.log(`     installed in ${folder ?? "no known folder"}`);
      return join(folder ?? shared, "cuebrook.exe");
    };
    const msi = find("msi", ".msi");
    const log = join(tmpdir(), "cuebrook-msi.log");
    run("msiexec", "/i", msi, "/qn", "/norestart", "/l*v", log);
    const program = where();
    if (!existsSync(program)) console.log(readFileSync(log, "utf16le").split("\n").slice(-80).join("\n"));
    check("msi", program);
    extended("msi", program);
    run("msiexec", "/x", msi, "/qn", "/norestart");
    if (existsSync(program)) {
      failed += 1;
      console.log("FAIL msi: it did not leave when uninstalled");
    }
    run(find("nsis", ".exe"), "/S");
    check("exe", where());
    extended("exe", where());
  },
};
systems[process.platform]();
process.exit(failed ? 1 : 0);
