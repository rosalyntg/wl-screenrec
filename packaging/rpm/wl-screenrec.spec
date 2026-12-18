%global debug_package %{nil}
%{!?_pkg_version: %global _pkg_version 0.1.0}

Name:           wl-screenrec
Version:        %{_pkg_version}
Release:        1%{?dist}
Summary:        High-performance DMA-BUF Wayland screen recorder with native GPUI GUI

License:        Apache-2.0
URL:            https://github.com/rry0ku/wl-screenrec
Provides:       wl-screenrec-gui = %{version}-%{release}
Requires:       slurp
Requires:       xdg-utils
Requires:       /usr/bin/ffmpeg
Requires:       /usr/bin/ffprobe
Requires:       /usr/bin/pactl
Requires:       /usr/bin/notify-send
%if 0%{?suse_version}
Requires:       libwayland-client0
Requires:       libvulkan1
Requires:       libfontconfig1
Recommends:     pipewire-tools
%else
Requires:       libwayland-client
Requires:       vulkan-loader
Requires:       fontconfig
Recommends:     pipewire-utils
%endif

%description
WL ScreenRec combines the zero-copy DMA-BUF and VAAPI wl-screenrec recorder
backend with a native Rust GPUI studio interface featuring live Wayland
viewfinder preview, movable/resizable webcam overlay, native refresh-rate
capture, per-application audio routing, and rolling instant replay buffers.

%prep
%setup -T -c -n %{name}-%{version}
cp -p %{_sourcedir}/LICENSE ./LICENSE

%install
rm -rf %{buildroot}
install -Dm755 %{_sourcedir}/wl-screenrec %{buildroot}%{_bindir}/wl-screenrec
install -Dm755 %{_sourcedir}/wl-screenrec-gui %{buildroot}%{_bindir}/wl-screenrec-gui

install -Dm644 %{_sourcedir}/wl-screenrec-gui.desktop \
  %{buildroot}%{_datadir}/applications/wl-screenrec-gui.desktop
install -Dm644 %{_sourcedir}/wl-screenrec-gui.png \
  %{buildroot}%{_datadir}/wl-screenrec-gui/wl-screenrec-gui.png

install -Dm644 %{_sourcedir}/icon-128.png \
  %{buildroot}%{_datadir}/icons/hicolor/128x128/apps/wl-screenrec-gui.png
install -Dm644 %{_sourcedir}/icon-256.png \
  %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/wl-screenrec-gui.png
install -Dm644 %{_sourcedir}/icon-512.png \
  %{buildroot}%{_datadir}/icons/hicolor/512x512/apps/wl-screenrec-gui.png

install -Dm644 %{_sourcedir}/wl-screenrec.bash \
  %{buildroot}%{_datadir}/bash-completion/completions/wl-screenrec
install -Dm644 %{_sourcedir}/_wl-screenrec \
  %{buildroot}%{_datadir}/zsh/site-functions/_wl-screenrec
install -Dm644 %{_sourcedir}/wl-screenrec.fish \
  %{buildroot}%{_datadir}/fish/vendor_completions.d/wl-screenrec.fish

%post
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || true
fi

%postun
if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || true
fi

%files
%license LICENSE
%{_bindir}/wl-screenrec
%{_bindir}/wl-screenrec-gui
%{_datadir}/applications/wl-screenrec-gui.desktop
%dir %{_datadir}/wl-screenrec-gui
%{_datadir}/wl-screenrec-gui/wl-screenrec-gui.png
%{_datadir}/icons/hicolor/128x128/apps/wl-screenrec-gui.png
%{_datadir}/icons/hicolor/256x256/apps/wl-screenrec-gui.png
%{_datadir}/icons/hicolor/512x512/apps/wl-screenrec-gui.png
%{_datadir}/bash-completion/completions/wl-screenrec
%{_datadir}/zsh/site-functions/_wl-screenrec
%{_datadir}/fish/vendor_completions.d/wl-screenrec.fish

%changelog
* Thu Dec 17 2026 rry0ku <rry0ku@users.noreply.github.com> - 0.1.0-1
- Initial WL ScreenRec v0.1.0 release with GPUI studio GUI and wl-screenrec backend.
