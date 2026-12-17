(() => {
  "use strict";

  const FORK_REPO = "rry0ku/wl-screenrec";
  const UPSTREAM_REPO = "rosalyntg/wl-screenrec";
  const RELEASES_PAGE = `https://github.com/${FORK_REPO}/releases`;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  // 1. Mobile Navigation Drawer
  const mobileBtn = document.getElementById("mobile-menu-btn");
  const mobileDrawer = document.getElementById("mobile-drawer");

  function setDrawerOpen(open) {
    if (!mobileBtn || !mobileDrawer) return;
    mobileBtn.setAttribute("aria-expanded", String(open));
    mobileDrawer.hidden = !open;
  }

  mobileBtn?.addEventListener("click", () => {
    const open = mobileBtn.getAttribute("aria-expanded") !== "true";
    setDrawerOpen(open);
  });

  mobileDrawer?.querySelectorAll("a").forEach((a) => {
    a.addEventListener("click", () => setDrawerOpen(false));
  });

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") setDrawerOpen(false);
  });

  // 2. Interactive Studio Preview Tabs (4 real screenshots)
  const views = [
    {
      src: "assets/1.png",
      width: 1344,
      height: 886,
      alt: "WL ScreenRec Record Studio showing live Wayland screen preview, Audio Capture controls, Save Folder settings, and F9 Start Recording bar",
      caption:
        "Live Wayland viewfinder (wlr-screencopy + ext-image-copy-capture), native max-Hz capture, auto-active PipeWire audio, and instant replay controls.",
    },
    {
      src: "assets/3.png",
      width: 1343,
      height: 877,
      alt: "WL ScreenRec Settings Appearance view showing OLED Black, Dark, and Light themes, continuous accent spectrum, UI scale, and timers",
      caption:
        "OLED Black, Dark, and Light Material 3 surfaces, draggable 36-hue WCAG AA spectrum, UI scaling (90% to 125%), countdown, and custom auto-stop timer.",
    },
    {
      src: "assets/2.png",
      width: 1345,
      height: 877,
      alt: "WL ScreenRec Presets and Profiles view with built-in one-tap presets and custom TOML profiles",
      caption:
        "One-tap built-in presets (Default, 4:4:4 HEVC, Replay 30s, v4l2 Webcam, Low-Power 30fps) plus custom user profiles saved in config.toml.",
    },
    {
      src: "assets/4.png",
      width: 1350,
      height: 884,
      alt: "WL ScreenRec Console and Diagnostics view showing generated CLI invocation, live process logs, and shell completions",
      caption:
        "Exact generated wl-screenrec CLI command with one-click copy, real-time stderr/stdout stream, verbosity toggles, and completions for 5 shells.",
    },
  ];

  const winTabs = Array.from(document.querySelectorAll(".win-tab"));
  const mainImg = document.getElementById("studio-main-img");
  const captionEl = document.getElementById("studio-caption-text");
  const stagePanel = document.getElementById("studio-stage-panel");

  function activateView(idx) {
    const item = views[idx];
    if (!item || !(mainImg instanceof HTMLImageElement)) return;

    winTabs.forEach((tab, i) => {
      const sel = i === idx;
      tab.classList.toggle("is-active", sel);
      tab.setAttribute("aria-selected", String(sel));
      tab.setAttribute("tabindex", sel ? "0" : "-1");
      if (sel && stagePanel) stagePanel.setAttribute("aria-labelledby", tab.id);
    });

    mainImg.classList.add("is-fading");
    window.setTimeout(() => {
      mainImg.src = item.src;
      mainImg.width = item.width;
      mainImg.height = item.height;
      mainImg.alt = item.alt;
      if (captionEl) captionEl.textContent = item.caption;
      mainImg.classList.remove("is-fading");
    }, 95);
  }

  winTabs.forEach((tab, idx) => {
    tab.setAttribute("tabindex", idx === 0 ? "0" : "-1");
    tab.addEventListener("click", () => activateView(idx));
    tab.addEventListener("keydown", (e) => {
      if (e.key === "ArrowRight") {
        e.preventDefault();
        const next = (idx + 1) % winTabs.length;
        activateView(next);
        winTabs[next].focus();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        const prev = (idx - 1 + winTabs.length) % winTabs.length;
        activateView(prev);
        winTabs[prev].focus();
      }
    });
  });

  // 3. Live GitHub Releases Sync + Direct Distro Downloads
  const distroCatalog = [
    {
      id: "arch",
      family: "arch",
      label: "Arch Linux",
      sub: "CachyOS, EndeavourOS, Manjaro (.pkg.tar.zst)",
      match: (name) => name.endsWith(".pkg.tar.zst"),
      command: (file) => `sudo pacman -U ${file}`,
      fallbackFile: "wl-screenrec-studio-*.pkg.tar.zst",
    },
    {
      id: "debian",
      family: "deb",
      label: "Debian Trixie",
      sub: "Debian 13+ (.deb)",
      match: (name) => name.endsWith("_debian-trixie.deb"),
      command: (file) => `sudo apt install ./${file}`,
      fallbackFile: "wl-screenrec_*_debian-trixie.deb",
    },
    {
      id: "ubuntu",
      family: "deb",
      label: "Ubuntu 24.04+",
      sub: "Pop!_OS, Linux Mint (.deb)",
      match: (name) => name.endsWith("_ubuntu-24.04.deb"),
      command: (file) => `sudo apt install ./${file}`,
      fallbackFile: "wl-screenrec_*_ubuntu-24.04.deb",
    },
    {
      id: "fedora",
      family: "rpm",
      label: "Fedora",
      sub: "Workstation & KDE Spin (.rpm)",
      match: (name) => name.endsWith(".fedora.rpm"),
      command: (file) => `sudo dnf install ./${file}`,
      fallbackFile: "wl-screenrec-*.fedora.rpm",
    },
    {
      id: "opensuse",
      family: "rpm",
      label: "openSUSE Tumbleweed",
      sub: "Rolling Tumbleweed (.rpm)",
      match: (name) => name.endsWith(".opensuse-tumbleweed.rpm"),
      command: (file) => `sudo zypper install ./${file}`,
      fallbackFile: "wl-screenrec-*.opensuse-tumbleweed.rpm",
    },
    {
      id: "tarball",
      family: "other",
      label: "Generic Linux",
      sub: "Portable archive with install.sh (.tar.gz)",
      match: (name) => name.endsWith("-linux-x86_64.tar.gz"),
      command: (file) => `tar -xzf ${file} && cd ${file.replace(/\.tar\.gz$/, "")} && sudo ./install.sh`,
      fallbackFile: "wl-screenrec-*-linux-x86_64.tar.gz",
    },
  ];

  const installRowsContainer = document.getElementById("install-rows");
  const releaseSyncStatus = document.getElementById("release-sync-status");
  const releaseMetaLine = document.getElementById("release-meta-line");
  const releasePrimaryLink = document.getElementById("release-primary-link");
  const releaseChecksumsLink = document.getElementById("release-checksums-link");
  const copyAnnounce = document.getElementById("copy-announce");
  const familyTabs = Array.from(document.querySelectorAll("[data-family]"));
  let activeFamily = "all";

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes <= 0) return "";
    const mb = bytes / (1024 * 1024);
    return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
  }

  function applyFamilyFilter() {
    if (!installRowsContainer) return;
    installRowsContainer.querySelectorAll(".install-row").forEach((row) => {
      const tag = row.getAttribute("data-family-tag");
      row.hidden = activeFamily !== "all" && tag !== activeFamily;
    });
  }

  familyTabs.forEach((tab) => {
    tab.addEventListener("click", () => {
      activeFamily = tab.getAttribute("data-family") || "all";
      familyTabs.forEach((t) => {
        const active = t === tab;
        t.classList.toggle("is-active", active);
        t.setAttribute("aria-selected", String(active));
      });
      applyFamilyFilter();
    });
  });

  function bindCopyButtons(scope) {
    scope.querySelectorAll(".copy-chip").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const cmd = btn.getAttribute("data-copy");
        if (!cmd) return;
        try {
          await navigator.clipboard.writeText(cmd);
          btn.textContent = "Copied";
          if (copyAnnounce) copyAnnounce.textContent = `Copied: ${cmd}`;
        } catch (_) {
          const codeEl = btn.previousElementSibling;
          if (codeEl) {
            const range = document.createRange();
            range.selectNodeContents(codeEl);
            const sel = window.getSelection();
            sel?.removeAllRanges();
            sel?.addRange(range);
          }
          btn.textContent = "Selected";
          if (copyAnnounce) copyAnnounce.textContent = "Command selected. Press Control C to copy.";
        }
        window.setTimeout(() => {
          btn.textContent = "Copy";
        }, 2000);
      });
    });
  }

  function renderDistroRows(release) {
    if (!installRowsContainer) return;
    const assets = Array.isArray(release?.assets) ? release.assets : [];
    installRowsContainer.textContent = "";

    const checksumAsset = assets.find((a) => a.name === "SHA256SUMS.txt");
    if (checksumAsset && releaseChecksumsLink instanceof HTMLAnchorElement) {
      releaseChecksumsLink.href = checksumAsset.browser_download_url;
      releaseChecksumsLink.hidden = false;
    }

    for (const entry of distroCatalog) {
      const matched = assets.find((a) => typeof a.name === "string" && entry.match(a.name));
      const filename = matched ? matched.name : entry.fallbackFile;
      const cmd = entry.command(filename);

      const row = document.createElement("div");
      row.className = "install-row";
      row.setAttribute("data-family-tag", entry.family);

      const head = document.createElement("div");
      head.className = "row-head";

      const info = document.createElement("div");
      info.className = "row-info";

      const labelLine = document.createElement("div");
      labelLine.className = "row-label-line";

      const labelSpan = document.createElement("span");
      labelSpan.className = "row-label";
      labelSpan.textContent = entry.label;
      labelLine.appendChild(labelSpan);

      if (matched?.size) {
        const sizePill = document.createElement("span");
        sizePill.className = "size-pill";
        sizePill.textContent = formatBytes(matched.size);
        labelLine.appendChild(sizePill);
      }

      const subSpan = document.createElement("span");
      subSpan.className = "row-sub";
      subSpan.textContent = matched ? matched.name : entry.sub;

      info.appendChild(labelLine);
      info.appendChild(subSpan);

      const dlLink = document.createElement("a");
      dlLink.className = matched ? "btn-dl-asset" : "btn-dl-asset is-secondary";
      dlLink.href = matched ? matched.browser_download_url : release?.html_url || RELEASES_PAGE;
      dlLink.target = "_blank";
      dlLink.rel = "noopener noreferrer";
      if (matched) {
        dlLink.setAttribute("download", matched.name);
        dlLink.textContent = "Download";
      } else {
        dlLink.textContent = "Releases page";
      }

      head.appendChild(info);
      head.appendChild(dlLink);

      const cmdWrap = document.createElement("div");
      cmdWrap.className = "row-cmd";

      const code = document.createElement("code");
      code.textContent = cmd;

      const copyBtn = document.createElement("button");
      copyBtn.type = "button";
      copyBtn.className = "copy-chip";
      copyBtn.setAttribute("data-copy", cmd);
      copyBtn.textContent = "Copy";

      cmdWrap.appendChild(code);
      cmdWrap.appendChild(copyBtn);

      row.appendChild(head);
      row.appendChild(cmdWrap);
      installRowsContainer.appendChild(row);
    }

    bindCopyButtons(installRowsContainer);
    applyFamilyFilter();
  }

  async function syncGithubReleases() {
    try {
      const res = await fetch(`https://api.github.com/repos/${FORK_REPO}/releases?per_page=1`, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const list = await res.json();
      const latest = Array.isArray(list) ? list[0] : null;

      if (!latest) {
        if (releaseSyncStatus) {
          releaseSyncStatus.textContent = "No tagged release published yet. Packages appear here automatically once a v* tag is pushed.";
        }
        if (releaseMetaLine) {
          releaseMetaLine.textContent = "Awaiting first tagged release on GitHub";
        }
        renderDistroRows(null);
        return;
      }

      const tag = latest.tag_name || latest.name || "Latest";
      const pubDate = latest.published_at
        ? new Date(latest.published_at).toLocaleDateString(undefined, {
            year: "numeric",
            month: "short",
            day: "numeric",
          })
        : "";
      const assetCount = Array.isArray(latest.assets) ? latest.assets.length : 0;

      if (releaseSyncStatus) {
        releaseSyncStatus.textContent = pubDate
          ? `Synced with GitHub Release ${tag} (${pubDate}, ${assetCount} assets)`
          : `Synced with GitHub Release ${tag} (${assetCount} assets)`;
      }
      if (releaseMetaLine) {
        releaseMetaLine.textContent = `Latest release: ${tag} · Direct downloads from GitHub`;
      }
      if (releasePrimaryLink instanceof HTMLAnchorElement && latest.html_url) {
        releasePrimaryLink.href = latest.html_url;
        releasePrimaryLink.textContent = `Release Notes (${tag})`;
      }

      renderDistroRows(latest);
    } catch (_) {
      if (releaseSyncStatus) {
        releaseSyncStatus.textContent = "Live GitHub release sync unavailable right now; download packages directly from GitHub Releases.";
      }
      renderDistroRows(null);
    }
  }

  // 4. Live GitHub Contributors Sync with Real PFPs (Fork + Upstream merged)
  const contribContainer = document.getElementById("contrib-list-container");
  const contribSyncStatus = document.getElementById("contrib-sync-status");
  const contribCountLabel = document.getElementById("contrib-count-label");

  async function fetchRepoContributors(repo) {
    const res = await fetch(`https://api.github.com/repos/${repo}/contributors?per_page=50`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    const data = await res.json();
    return Array.isArray(data) ? data : [];
  }

  function sizedAvatar(url, size) {
    return url.includes("?") ? `${url}&s=${size}` : `${url}?s=${size}`;
  }

  function renderContributorsGrid(list) {
    if (!contribContainer) return;
    contribContainer.textContent = "";

    if (!list.length) {
      const empty = document.createElement("div");
      empty.className = "state-message";
      empty.innerHTML =
        'No contributor profiles returned. View contributors directly on <a href="https://github.com/rry0ku/wl-screenrec/graphs/contributors" target="_blank" rel="noopener noreferrer">GitHub</a>.';
      contribContainer.appendChild(empty);
      return;
    }

    const ul = document.createElement("ul");
    ul.className = "contrib-grid";

    for (const person of list) {
      const li = document.createElement("li");
      const link = document.createElement("a");
      link.className = "contrib-card";
      link.href = person.html_url;
      link.target = "_blank";
      link.rel = "noopener noreferrer";

      const img = document.createElement("img");
      img.className = "contrib-avatar";
      img.src = sizedAvatar(person.avatar_url, 96);
      img.alt = `${person.login} GitHub avatar`;
      img.width = 38;
      img.height = 38;
      img.loading = "lazy";

      const meta = document.createElement("span");
      meta.className = "contrib-meta";

      const login = document.createElement("span");
      login.className = "contrib-login";
      login.textContent = person.login;

      const commits = document.createElement("span");
      commits.className = "contrib-commits";
      commits.textContent =
        person.contributions === 1
          ? "1 commit"
          : `${person.contributions} commits`;

      meta.appendChild(login);
      meta.appendChild(commits);
      link.appendChild(img);
      link.appendChild(meta);
      li.appendChild(link);
      ul.appendChild(li);
    }

    contribContainer.appendChild(ul);
  }

  async function syncContributors() {
    try {
      const results = await Promise.allSettled([
        fetchRepoContributors(FORK_REPO),
        fetchRepoContributors(UPSTREAM_REPO),
      ]);

      const merged = new Map();
      for (const r of results) {
        if (r.status !== "fulfilled") continue;
        for (const item of r.value) {
          if (!item || !item.login || item.type === "Bot") continue;
          const key = item.login.toLowerCase();
          const existing = merged.get(key);
          if (!existing || item.contributions > existing.contributions) {
            merged.set(key, {
              login: item.login,
              avatar_url: item.avatar_url,
              html_url: item.html_url,
              contributions: item.contributions || 0,
            });
          }
        }
      }

      const sorted = Array.from(merged.values()).sort(
        (a, b) => b.contributions - a.contributions
      );

      if (sorted.length === 0) throw new Error("Empty contributor response");

      // Refresh featured maintainer PFPs directly from live API response when available
      const pfpUpstream = document.getElementById("pfp-upstream");
      const pfpGui = document.getElementById("pfp-gui");
      const upstreamPerson = merged.get("rosalyntg") || merged.get("russelltg");
      const guiPerson = merged.get("rry0ku");
      if (upstreamPerson && pfpUpstream instanceof HTMLImageElement) {
        pfpUpstream.src = sizedAvatar(upstreamPerson.avatar_url, 128);
      }
      if (guiPerson && pfpGui instanceof HTMLImageElement) {
        pfpGui.src = sizedAvatar(guiPerson.avatar_url, 128);
      }

      if (contribSyncStatus) {
        contribSyncStatus.textContent = "Synced live from GitHub (core + GPUI studio)";
      }
      if (contribCountLabel) {
        contribCountLabel.textContent = `${sorted.length} contributors`;
      }
      renderContributorsGrid(sorted);
    } catch (_) {
      if (contribSyncStatus) {
        contribSyncStatus.textContent = "Could not reach GitHub API right now.";
      }
      if (contribCountLabel) {
        contribCountLabel.textContent = "GitHub";
      }
      if (contribContainer) {
        contribContainer.innerHTML =
          '<div class="state-message">GitHub API rate limit or offline connection prevented loading live contributor avatars. <a href="https://github.com/rry0ku/wl-screenrec/graphs/contributors" target="_blank" rel="noopener noreferrer">Open contributors on GitHub</a>.</div>';
      }
    }
  }

  // 5. Scroll Reveal & Benchmark Bars
  const benchSplit = document.getElementById("bench-meters");
  const revealNodes = Array.from(document.querySelectorAll(".reveal"));

  if (!reducedMotion.matches && "IntersectionObserver" in window) {
    const revObs = new IntersectionObserver(
      (entries, obs) => {
        for (const entry of entries) {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-shown");
            obs.unobserve(entry.target);
          }
        }
      },
      { threshold: 0.12 }
    );
    revealNodes.forEach((n) => revObs.observe(n));

    if (benchSplit) {
      const benchObs = new IntersectionObserver(
        (entries, obs) => {
          for (const entry of entries) {
            if (entry.isIntersecting) {
              entry.target.classList.add("is-visible");
              obs.unobserve(entry.target);
            }
          }
        },
        { threshold: 0.2 }
      );
      benchObs.observe(benchSplit);
    }
  } else {
    revealNodes.forEach((n) => n.classList.add("is-shown"));
    benchSplit?.classList.add("is-visible");
  }

  syncGithubReleases();
  syncContributors();
})();
