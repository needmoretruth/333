# The Fedora package, from the folder `n333-pack tree` makes (`n333-pack rpm` passes it as _tree).
# rpmbuild reads what the programs link against by itself; the libraries the
# window opens while running, which no linker records, are named here by their
# library names, so any rpm system's packages of them answer.
Name:           333-standard
Version:        %{_version}
Release:        1
Summary:        333 Standard, a 333 node with its window
License:        Apache-2.0
URL:            https://github.com/needmoretruth/333
ExclusiveArch:  x86_64
Requires:       libEGL.so.1()(64bit) libGL.so.1()(64bit)
Requires:       libwayland-client.so.0()(64bit) libwayland-cursor.so.0()(64bit) libwayland-egl.so.1()(64bit)
Requires:       libX11.so.6()(64bit) libX11-xcb.so.1()(64bit) libXcursor.so.1()(64bit) libXi.so.6()(64bit) libXrender.so.1()(64bit)
Requires:       libxkbcommon.so.0()(64bit) libxkbcommon-x11.so.0()(64bit)

%global debug_package %{nil}
%global __strip /bin/true

%description
Runs a 333 node and its official modules (update, archive, meet, Tor, ESP32 boards), shows
whether it is in touch, and starts it again after every restart.

%install
cp -a %{_tree}/usr %{buildroot}/

%files
%license /usr/share/doc/333-standard/copyright
%license /usr/share/doc/333-standard/LICENSE.*
%license /usr/share/doc/333-standard/NOTICES.*
%license /usr/share/doc/333-standard/THIRD-PARTY.md
/usr/bin/333-standard
/usr/bin/333-nano
/usr/lib/udev/rules.d/70-333-boards.rules
/usr/lib/333
/usr/share/applications/333-standard.desktop
/usr/share/icons/hicolor/*/apps/333-standard.png
