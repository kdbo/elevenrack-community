"""Build the Eleven Rack User IR Loader (tools/user-ir-loader) for macOS
(universal .app), and with --cross for Linux and Windows in Docker. The
results go to extracted/ (ignored); the tool contains no firmware."""
import argparse
from windows_release import windows_command, verify_relocations
import plistlib
import shutil
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / 'tools/user-ir-loader'
OUTPUT = ROOT / 'extracted'
TITLE = 'Eleven Rack User IR Loader'
EXECUTABLE = 'user-ir-loader'
CARGO = Path.home() / '.cargo/bin/cargo'
MAC_TARGETS = ('x86_64-apple-darwin', 'aarch64-apple-darwin')


def version():
    for line in (SOURCE / 'Cargo.toml').read_text().splitlines():
        if line.startswith('version = '):
            return line.split('"')[1]
    raise ValueError('No version in Cargo.toml')


def fresh(path):
    if path.exists():
        raise FileExistsError(f'{path.name} exists: move it away first')
    return path


def mac():
    subprocess.run([CARGO, 'test', '--release', '--locked'], cwd=SOURCE, check=True)
    for target in MAC_TARGETS:
        subprocess.run([CARGO, 'build', '--release', '--locked', '--target', target], cwd=SOURCE, check=True)
    app = fresh(OUTPUT / f'{TITLE}.app')
    binary = app / 'Contents/MacOS' / EXECUTABLE
    binary.parent.mkdir(parents=True)
    subprocess.run(['lipo', '-create', *(SOURCE / 'target' / t / 'release' / EXECUTABLE for t in MAC_TARGETS),
                    '-output', binary], check=True)
    with (app / 'Contents/Info.plist').open('wb') as plist:
        plistlib.dump({
            'CFBundleName': TITLE,
            'CFBundleDisplayName': TITLE,
            'CFBundleIdentifier': 'local.elevenrack.user-ir-loader',
            'CFBundleExecutable': EXECUTABLE,
            'CFBundlePackageType': 'APPL',
            'CFBundleShortVersionString': version(),
            'CFBundleVersion': version(),
            'LSMinimumSystemVersion': '11.0',
            'NSHighResolutionCapable': True,
        }, plist)
    subprocess.run(['codesign', '--force', '--sign', '-', app], check=True)
    subprocess.run(['codesign', '--verify', '--strict', app], check=True)
    subprocess.run(['lipo', binary, '-verify_arch', 'x86_64', 'arm64'], check=True)
    print(f'Built {app}')


def cross():
    image = 'elevenrack-ir-loader-build'
    subprocess.run(['docker', 'build', '--platform', 'linux/amd64', '-t', image, SOURCE / 'docker'], check=True)
    target_dir = OUTPUT / '.ir-loader-docker-target'
    target_dir.mkdir(exist_ok=True)
    command = ('cargo test --release --locked --target x86_64-unknown-linux-gnu'
               ' && cargo build --release --locked --target x86_64-unknown-linux-gnu'
               ' && ' + windows_command([]))
    subprocess.run(['docker', 'run', '--rm', '--platform', 'linux/amd64', '-v', f'{SOURCE}:/work',
                    '-v', f'{target_dir}:/target', '-v', 'elevenrack-cargo-registry:/usr/local/cargo/registry',
                    '-e', 'CARGO_TARGET_DIR=/target', image, 'sh', '-c', command], check=True)
    linux = fresh(OUTPUT / f'{TITLE} (Linux x86_64)')
    linux.mkdir()
    shutil.copy(target_dir / 'x86_64-unknown-linux-gnu/release' / EXECUTABLE, linux / EXECUTABLE)
    (linux / EXECUTABLE).chmod(0o755)
    exe = target_dir / 'x86_64-pc-windows-gnu/release' / f'{EXECUTABLE}.exe'
    verify_relocations(exe.read_bytes())
    windows = fresh(OUTPUT / f'{TITLE} (Windows x86_64)')
    windows.mkdir()
    shutil.copy(exe, windows / f'{TITLE}.exe')
    print(f'Built {linux} and {windows}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--cross', action='store_true', help='also build Linux and Windows in Docker')
    args = parser.parse_args()
    mac()
    if args.cross:
        cross()
