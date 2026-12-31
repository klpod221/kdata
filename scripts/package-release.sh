#!/usr/bin/env bash
# ------------------------------------------
# Package a built `kdata` release binary into native installers and archives.
# Usage: scripts/package-release.sh <linux|macos|windows> <target-triple> <asset-suffix> <version>
# Example: scripts/package-release.sh linux x86_64-unknown-linux-gnu linux-x86_64 0.1.0
# ------------------------------------------
set -euo pipefail

if [[ $# -ne 4 ]]; then
    echo "Usage: $0 <linux|macos|windows> <target-triple> <asset-suffix> <version>"
    exit 1
fi

PLATFORM="$1"
TARGET="$2"
SUFFIX="$3"
VERSION="$4"

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN_DIR="$ROOT/target/$TARGET/release"
DIST="$ROOT/dist"
STAGE="$DIST/stage-$SUFFIX"
ARCHIVE_BASE="kdata-$VERSION-$SUFFIX"
RELEASE_DATE="$(date -u +%Y-%m-%d)"

rm -rf "$STAGE"
mkdir -p "$STAGE" "$DIST"
trap 'rm -rf "$STAGE"' EXIT

package_linux() {
    local deb_arch rpm_arch deb_version rpm_version rpm_release
    case "$SUFFIX" in
        *aarch64*|*arm64*)
            deb_arch="arm64"
            rpm_arch="aarch64"
            ;;
        *)
            deb_arch="amd64"
            rpm_arch="x86_64"
            ;;
    esac

    # Debian sorts prerelease versions using '~' (e.g. 0.1.0~beta.1 < 0.1.0)
    deb_version="${VERSION//-/\~}"
    # RPM disallows '-' in Version; split prerelease into Release (0.<pre> < 1)
    if [[ "$VERSION" == *-* ]]; then
        rpm_version="${VERSION%%-*}"
        rpm_release="0.${VERSION#*-}"
    else
        rpm_version="$VERSION"
        rpm_release="1"
    fi

    # 1. Portable tarball (also used by AUR kdata-bin and Flatpak CI)
    local tar_stage="$STAGE/tar"
    mkdir -p "$tar_stage"
    install -Dm755 "$BIN_DIR/kdata" "$tar_stage/kdata"
    strip "$tar_stage/kdata" || true

    install -Dm644 "$ROOT/packaging/linux/com.klpod221.KData.desktop" \
        "$tar_stage/share/applications/com.klpod221.KData.desktop"
    install -Dm644 "$ROOT/packaging/linux/com.klpod221.KData.metainfo.xml" \
        "$tar_stage/share/metainfo/com.klpod221.KData.metainfo.xml"
    sed -i "s/@VERSION@/$VERSION/g; s/@DATE@/$RELEASE_DATE/g" \
        "$tar_stage/share/metainfo/com.klpod221.KData.metainfo.xml"

    install -Dm644 "$ROOT/packaging/icons/kdata-256.png" \
        "$tar_stage/share/icons/hicolor/256x256/apps/com.klpod221.KData.png"
    install -Dm644 "$ROOT/packaging/icons/kdata-512.png" \
        "$tar_stage/share/icons/hicolor/512x512/apps/com.klpod221.KData.png"

    tar -czf "$DIST/$ARCHIVE_BASE.tar.gz" -C "$tar_stage" .

    # 2. Debian (.deb)
    if command -v dpkg-deb >/dev/null 2>&1; then
        local deb_dir="$STAGE/deb"
        mkdir -p "$deb_dir/DEBIAN" "$deb_dir/usr/bin" "$deb_dir/usr/share/doc/kdata"
        install -Dm755 "$tar_stage/kdata" "$deb_dir/usr/bin/kdata"
        cp -r "$tar_stage/share/." "$deb_dir/usr/share/"
        install -Dm644 "$ROOT/LICENSE" "$deb_dir/usr/share/doc/kdata/copyright"

        cat > "$deb_dir/DEBIAN/control" <<EOF
Package: kdata
Version: $deb_version
Section: devel
Priority: optional
Architecture: $deb_arch
Maintainer: klpod221 <klpod221@gmail.com>
Depends: libc6, libgcc-s1, libfontconfig1, libxcb1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0
Homepage: https://github.com/klpod221/kdata
Description: Pure-Rust GPUI database client with collections, environments, and multi-format importers
EOF
        dpkg-deb --build --root-owner-group "$deb_dir" "$DIST/KData_${VERSION}_${deb_arch}.deb"
    fi

    # 3. RPM (.rpm)
    if command -v rpmbuild >/dev/null 2>&1; then
        local rpm_top="$STAGE/rpmbuild"
        mkdir -p "$rpm_top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}
        cat > "$rpm_top/SPECS/kdata.spec" <<EOF
Name:           KData
Version:        $rpm_version
Release:        $rpm_release
Summary:        Pure-Rust GPUI database client
License:        GPL-3.0-or-later
URL:            https://github.com/klpod221/kdata
Requires:       fontconfig, libxcb, libxkbcommon, libxkbcommon-x11, wayland-client

%define _binary_payload w2.xzdio

%description
Pure-Rust GPUI database client with collections, environments, code generation, and multi-format importers.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share %{buildroot}/usr/share/licenses/kdata
install -Dm755 "$tar_stage/kdata" %{buildroot}/usr/bin/kdata
cp -r "$tar_stage/share/." %{buildroot}/usr/share/
install -Dm644 "$ROOT/LICENSE" %{buildroot}/usr/share/licenses/kdata/LICENSE

%files
/usr/bin/kdata
/usr/share/applications/com.klpod221.KData.desktop
/usr/share/metainfo/com.klpod221.KData.metainfo.xml
/usr/share/icons/hicolor/256x256/apps/com.klpod221.KData.png
/usr/share/icons/hicolor/512x512/apps/com.klpod221.KData.png
/usr/share/licenses/kdata/LICENSE
EOF
        rpmbuild --define "_topdir $rpm_top" --target "$rpm_arch" -bb "$rpm_top/SPECS/kdata.spec"
        find "$rpm_top/RPMS" -name "*.rpm" -exec cp {} "$DIST/" \;
    fi

    # 4. AppImage (.AppImage)
    if [[ "${SKIP_APPIMAGE:-0}" != "1" ]]; then
        local appdir="$STAGE/KData.AppDir"
        local tool="$STAGE/appimagetool"
        mkdir -p "$appdir/usr/bin" "$appdir/usr/share"
        install -Dm755 "$tar_stage/kdata" "$appdir/usr/bin/kdata"
        cp -r "$tar_stage/share/." "$appdir/usr/share/"
        cp "$tar_stage/share/applications/com.klpod221.KData.desktop" "$appdir/com.klpod221.KData.desktop"
        cp "$ROOT/packaging/icons/kdata-256.png" "$appdir/com.klpod221.KData.png"
        cp "$ROOT/packaging/icons/kdata-256.png" "$appdir/.DirIcon"

        cat > "$appdir/AppRun" <<'EOF'
#!/usr/bin/env bash
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/kdata" "$@"
EOF
        chmod +x "$appdir/AppRun"

        wget -q "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${rpm_arch}.AppImage" -O "$tool"
        chmod +x "$tool"
        ARCH="$rpm_arch" "$tool" --appimage-extract-and-run "$appdir" "$DIST/KData_${VERSION}_${deb_arch}.AppImage"
    fi
}

package_macos() {
    local mac_arch
    case "$SUFFIX" in
        *aarch64*|*arm64*) mac_arch="aarch64" ;;
        *) mac_arch="x64" ;;
    esac

    local app="$STAGE/KData.app"
    local iconset="$STAGE/KData.iconset"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"

    install -m755 "$BIN_DIR/kdata" "$app/Contents/MacOS/kdata"

    for size in 16 32 64 128 256 512; do
        sips -z "$size" "$size" "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}.png" >/dev/null
        sips -z $((size * 2)) $((size * 2)) "$ROOT/app-icon.png" --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/KData.icns"
    rm -rf "$iconset"

    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>KData</string>
    <key>CFBundleDisplayName</key><string>KData</string>
    <key>CFBundleIdentifier</key><string>com.klpod221.KData</string>
    <key>CFBundleExecutable</key><string>kdata</string>
    <key>CFBundleIconFile</key><string>KData</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
</dict>
</plist>
EOF

    # 1. .app.tar.gz bundle
    tar -czf "$DIST/KData_${VERSION}_${mac_arch}.app.tar.gz" -C "$STAGE" KData.app

    # 2. .dmg disk image with /Applications symlink
    local dmg_stage="$STAGE/dmg"
    mkdir -p "$dmg_stage"
    cp -R "$app" "$dmg_stage/KData.app"
    ln -s /Applications "$dmg_stage/Applications"
    hdiutil create -volname "KData" -srcfolder "$dmg_stage" -ov -format UDZO \
        "$DIST/KData_${VERSION}_${mac_arch}.dmg"
}

package_windows() {
    local win_stage win_zip_out win_dist exe_win lic_win ico_win msi_version
    msi_version="${VERSION%%-*}"

    mkdir -p "$STAGE/zip"
    install -m755 "$BIN_DIR/kdata.exe" "$STAGE/zip/kdata.exe"
    install -m644 "$ROOT/LICENSE" "$STAGE/zip/LICENSE"

    win_stage="$(cygpath -w "$STAGE/zip")"
    win_zip_out="$(cygpath -w "$DIST/$ARCHIVE_BASE.zip")"
    powershell -NoProfile -Command "Compress-Archive -Path '$win_stage\\*' -DestinationPath '$win_zip_out' -Force"

    win_dist="$(cygpath -w "$DIST")"
    exe_win="$(cygpath -w "$BIN_DIR/kdata.exe")"
    lic_win="$(cygpath -w "$ROOT/LICENSE")"
    ico_win="$(cygpath -w "$ROOT/packaging/icons/kdata.ico")"

    # 2. NSIS installer (*_x64-setup.exe)
    if command -v makensis >/dev/null 2>&1; then
        cat > "$STAGE/kdata.nsi" <<EOF
!include "MUI2.nsh"
Name "KData"
OutFile "$win_dist\\KData_${VERSION}_x64-setup.exe"
InstallDir "\$PROGRAMFILES64\\KData"
InstallDirRegKey HKLM "Software\\KData" "Install_Dir"
RequestExecutionLevel admin
Unicode True

!define MUI_ICON "$ico_win"
!define MUI_UNICON "$ico_win"
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "KData"
  SetOutPath "\$INSTDIR"
  File "$exe_win"
  File "$lic_win"
  CreateDirectory "\$SMPROGRAMS\\KData"
  CreateShortCut "\$SMPROGRAMS\\KData\\KData.lnk" "\$INSTDIR\\kdata.exe" "" "\$INSTDIR\\kdata.exe" 0
  CreateShortCut "\$DESKTOP\\KData.lnk" "\$INSTDIR\\kdata.exe" "" "\$INSTDIR\\kdata.exe" 0
  WriteRegStr HKLM "Software\\KData" "Install_Dir" "\$INSTDIR"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KData" "DisplayName" "KData"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KData" "DisplayVersion" "$VERSION"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KData" "Publisher" "klpod221"
  WriteRegStr HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KData" "UninstallString" '"\$INSTDIR\\uninstall.exe"'
  WriteUninstaller "\$INSTDIR\\uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "\$INSTDIR\\kdata.exe"
  Delete "\$INSTDIR\\LICENSE"
  Delete "\$INSTDIR\\uninstall.exe"
  RMDir "\$INSTDIR"
  Delete "\$SMPROGRAMS\\KData\\KData.lnk"
  RMDir "\$SMPROGRAMS\\KData"
  Delete "\$DESKTOP\\KData.lnk"
  DeleteRegKey HKLM "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\KData"
  DeleteRegKey HKLM "Software\\KData"
SectionEnd
EOF
        makensis "$(cygpath -w "$STAGE/kdata.nsi")"
    fi

    # 3. WiX v5 MSI installer (*_x64_en-US.msi)
    if command -v wix >/dev/null 2>&1; then
        cat > "$STAGE/kdata.wxs" <<EOF
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="KData"
           Manufacturer="klpod221"
           Version="$msi_version"
           UpgradeCode="7B2E4D19-6C3A-4E88-9F12-3D5B7A9E0201"
           Scope="perMachine">
    <MajorUpgrade DowngradeErrorMessage="A newer version of KData is already installed." />
    <MediaTemplate EmbedCab="yes" />
    <Icon Id="KDataIcon" SourceFile="$ico_win" />
    <Property Id="ARPPRODUCTICON" Value="KDataIcon" />

    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="KData" />
    </StandardDirectory>
    <StandardDirectory Id="ProgramMenuFolder">
      <Directory Id="AppProgramsFolder" Name="KData" />
    </StandardDirectory>

    <Feature Id="MainFeature" Title="KData" Level="1">
      <Component Id="MainExe" Directory="INSTALLFOLDER" Guid="4C8F1A37-2D9E-4B55-8A61-6E3C9D2F0202">
        <File Id="KDataExe" Source="$exe_win" KeyPath="yes">
          <Shortcut Id="StartMenuShortcut"
                    Directory="AppProgramsFolder"
                    Name="KData"
                    Icon="KDataIcon"
                    Advertise="yes" />
        </File>
        <File Id="LicenseFile" Source="$lic_win" />
      </Component>
      <Component Id="StartMenuCleanup" Directory="AppProgramsFolder" Guid="8A1D5E64-7B2C-4F19-A342-9C7E1B4A0203">
        <RemoveFolder Id="RemoveAppProgramsFolder" On="uninstall" />
        <RegistryValue Root="HKCU" Key="Software\\klpod221\\KData" Name="installed" Type="integer" Value="1" KeyPath="yes" />
      </Component>
    </Feature>
  </Package>
</Wix>
EOF
        wix build -arch x64 -o "$win_dist\\KData_${VERSION}_x64_en-US.msi" "$(cygpath -w "$STAGE/kdata.wxs")"
    fi
}

case "$PLATFORM" in
    linux) package_linux ;;
    macos) package_macos ;;
    windows) package_windows ;;
    *)
        echo "Unknown platform: $PLATFORM"
        exit 1
        ;;
esac

rm -rf "$STAGE"
echo "Packaged assets:"
ls -lh "$DIST"/
