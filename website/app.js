(() => {
  "use strict";

  const FORK_REPO = "rry0ku/wl-screenrec";
  const RELEASES_PAGE = `https://github.com/${FORK_REPO}/releases`;
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const SYNC_DATA = window.WL_SCREENREC_DATA || {};

  // 1. Mobile Navigation Drawer
  const mobileBtn = document.getElementById("mobile-menu-btn");
  const mobileDrawer = document.getElementById("mobile-drawer");

  function setDrawerOpen(open) {
    if (!mobileBtn || !mobileDrawer) return;
    mobileBtn.setAttribute("aria-expanded", String(open));
    mobileBtn.textContent = open ? "Close" : "Menu";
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

  // 3. Live GitHub Releases Sync + Interactive Distro Selector
  const distroCatalog = [
    {
      id: "arch",
      label: "Arch Linux",
      sub: "CachyOS, EndeavourOS, Manjaro",
      ext: ".pkg.tar.zst",
      match: (name) => name.endsWith(".pkg.tar.zst"),
      command: (file) => `sudo pacman -U ${file}`,
      fallbackFile: "wl-screenrec-studio-*.pkg.tar.zst",
    },
    {
      id: "debian",
      label: "Debian Trixie",
      sub: "Debian 13+",
      ext: ".deb",
      match: (name) => name.endsWith("_debian-trixie.deb"),
      command: (file) => `sudo apt install ./${file}`,
      fallbackFile: "wl-screenrec_*_debian-trixie.deb",
    },
    {
      id: "ubuntu",
      label: "Ubuntu 24.04+",
      sub: "Pop!_OS, Linux Mint",
      ext: ".deb",
      match: (name) => name.endsWith("_ubuntu-24.04.deb"),
      command: (file) => `sudo apt install ./${file}`,
      fallbackFile: "wl-screenrec_*_ubuntu-24.04.deb",
    },
    {
      id: "fedora",
      label: "Fedora",
      sub: "Workstation & KDE Spin",
      ext: ".rpm",
      match: (name) => name.endsWith(".fedora.rpm"),
      command: (file) => `sudo dnf install ./${file}`,
      fallbackFile: "wl-screenrec-*.fedora.rpm",
    },
    {
      id: "opensuse",
      label: "openSUSE Tumbleweed",
      sub: "Rolling release",
      ext: ".rpm",
      match: (name) => name.endsWith(".opensuse-tumbleweed.rpm"),
      command: (file) => `sudo zypper install ./${file}`,
      fallbackFile: "wl-screenrec-*.opensuse-tumbleweed.rpm",
    },
    {
      id: "tarball",
      label: "Generic Linux",
      sub: "Portable archive + install.sh",
      ext: ".tar.gz",
      match: (name) => name.endsWith("-linux-x86_64.tar.gz"),
      command: (file) =>
        `tar -xzf ${file} && cd ${file.replace(/\.tar\.gz$/, "")} && sudo ./install.sh`,
      fallbackFile: "wl-screenrec-*-linux-x86_64.tar.gz",
    },
  ];

  const distroRail = document.getElementById("distro-rail");
  const distroDetail = document.getElementById("distro-detail");
  const detailSub = document.getElementById("detail-sub");
  const detailTitle = document.getElementById("detail-title");
  const detailSize = document.getElementById("detail-size");
  const detailFilename = document.getElementById("detail-filename");
  const detailDlBtn = document.getElementById("detail-dl-btn");
  const detailHint = document.getElementById("detail-hint");
  const detailCmd = document.getElementById("detail-cmd");
  const detailCopyBtn = document.getElementById("detail-copy-btn");
  const releaseMetaLine = document.getElementById("release-meta-line");
  const releasePrimaryLink = document.getElementById("release-primary-link");
  const releaseChecksumsLink = document.getElementById("release-checksums-link");
  const copyAnnounce = document.getElementById("copy-announce");

  let activeDistroIndex = 0;
  let resolvedDistros = [];

  function formatBytes(bytes) {
    if (!Number.isFinite(bytes) || bytes <= 0) return "";
    const mb = bytes / (1024 * 1024);
    return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(bytes / 1024)} KB`;
  }

  detailCopyBtn?.addEventListener("click", async () => {
    const cmd = detailCopyBtn.getAttribute("data-copy");
    if (!cmd) return;
    try {
      await navigator.clipboard.writeText(cmd);
      detailCopyBtn.textContent = "Copied";
      if (copyAnnounce) copyAnnounce.textContent = `Copied: ${cmd}`;
    } catch (_) {
      if (detailCmd) {
        const range = document.createRange();
        range.selectNodeContents(detailCmd);
        const sel = window.getSelection();
        sel?.removeAllRanges();
        sel?.addRange(range);
      }
      detailCopyBtn.textContent = "Selected";
      if (copyAnnounce) copyAnnounce.textContent = "Command selected. Press Control C to copy.";
    }
    window.setTimeout(() => {
      detailCopyBtn.textContent = "Copy";
    }, 2000);
  });

  function selectDistro(idx) {
    const item = resolvedDistros[idx];
    if (!item || !distroRail) return;
    activeDistroIndex = idx;

    const rows = Array.from(distroRail.querySelectorAll(".distro-option"));
    rows.forEach((row, i) => {
      const selected = i === idx;
      row.classList.toggle("is-active", selected);
      const btn = row.querySelector(".distro-select");
      if (btn) {
        btn.setAttribute("aria-selected", String(selected));
        btn.setAttribute("tabindex", selected ? "0" : "-1");
        if (selected && distroDetail) {
          distroDetail.setAttribute("aria-labelledby", btn.id);
        }
      }
      if (selected && window.matchMedia("(max-width: 640px)").matches) {
        row.scrollIntoView({ behavior: "smooth", block: "nearest", inline: "center" });
      }
    });

    if (detailSub) detailSub.textContent = item.sub;
    if (detailTitle) detailTitle.textContent = item.label;
    if (detailSize) {
      if (item.sizeText) {
        detailSize.textContent = item.sizeText;
        detailSize.hidden = false;
      } else {
        detailSize.hidden = true;
      }
    }
    if (detailFilename) detailFilename.textContent = item.filename;
    if (detailDlBtn instanceof HTMLAnchorElement) {
      detailDlBtn.href = item.downloadUrl;
      if (item.matched) {
        detailDlBtn.setAttribute("download", item.filename);
        detailDlBtn.textContent = `Download ${item.ext}`;
      } else {
        detailDlBtn.removeAttribute("download");
        detailDlBtn.textContent = "Open GitHub Releases";
      }
    }
    if (detailHint) {
      detailHint.textContent = item.matched
        ? "Direct package from GitHub Releases"
        : "Download package from the GitHub Releases page";
    }
    if (detailCmd) detailCmd.textContent = item.cmd;
    if (detailCopyBtn) detailCopyBtn.setAttribute("data-copy", item.cmd);
  }

  function renderDistroPicker(release) {
    if (!distroRail) return;
    const assets = Array.isArray(release?.assets) ? release.assets : [];
    distroRail.textContent = "";

    const checksumAsset = assets.find((a) => a.name === "SHA256SUMS.txt");
    if (checksumAsset && releaseChecksumsLink instanceof HTMLAnchorElement) {
      releaseChecksumsLink.href = checksumAsset.browser_download_url;
      releaseChecksumsLink.hidden = false;
    }

    resolvedDistros = distroCatalog.map((entry) => {
      const matched = assets.find((a) => typeof a.name === "string" && entry.match(a.name));
      const filename = matched ? matched.name : entry.fallbackFile;
      const sizeText = matched?.size_label || (matched?.size ? formatBytes(matched.size) : "");
      return {
        ...entry,
        matched: Boolean(matched),
        filename,
        sizeText,
        downloadUrl: matched ? matched.browser_download_url : release?.html_url || RELEASES_PAGE,
        cmd: entry.command(filename),
      };
    });

    resolvedDistros.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = "distro-option";

      const btn = document.createElement("button");
      btn.type = "button";
      btn.setAttribute("role", "tab");
      btn.id = `distro-tab-${item.id}`;
      btn.className = "distro-select";
      btn.setAttribute("aria-controls", "distro-detail");

      const main = document.createElement("span");
      main.className = "distro-opt-main";

      const name = document.createElement("span");
      name.className = "distro-opt-name";
      name.textContent = item.label;

      const sub = document.createElement("span");
      sub.className = "distro-opt-sub";
      sub.textContent = item.sub;

      main.appendChild(name);
      main.appendChild(sub);

      const ext = document.createElement("span");
      ext.className = "distro-opt-ext";
      ext.textContent = item.sizeText || item.ext;

      btn.appendChild(main);
      btn.appendChild(ext);

      btn.addEventListener("click", () => selectDistro(idx));
      btn.addEventListener("keydown", (e) => {
        if (e.key === "ArrowDown" || e.key === "ArrowRight") {
          e.preventDefault();
          const next = (idx + 1) % resolvedDistros.length;
          selectDistro(next);
          distroRail.querySelectorAll(".distro-select")[next]?.focus();
        } else if (e.key === "ArrowUp" || e.key === "ArrowLeft") {
          e.preventDefault();
          const prev = (idx - 1 + resolvedDistros.length) % resolvedDistros.length;
          selectDistro(prev);
          distroRail.querySelectorAll(".distro-select")[prev]?.focus();
        }
      });

      row.appendChild(btn);
      distroRail.appendChild(row);
    });

    selectDistro(activeDistroIndex);
  }

  function initReleases() {
    const latest = SYNC_DATA.release || null;
    if (!latest) {
      if (releaseMetaLine) {
        releaseMetaLine.textContent = "Awaiting first release";
        releaseMetaLine.hidden = false;
      }
      renderDistroPicker(null);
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

    if (releaseMetaLine) {
      releaseMetaLine.textContent = pubDate ? `${tag} · ${pubDate}` : tag;
      releaseMetaLine.hidden = false;
    }
    if (releasePrimaryLink instanceof HTMLAnchorElement && latest.html_url) {
      releasePrimaryLink.href = latest.html_url;
      releasePrimaryLink.textContent = `Release notes (${tag})`;
    }

    renderDistroPicker(latest);
  }

  // 4. Contributors Roster (Zero rate-limit static snapshot synced by GitHub Actions)
  const contribContainer = document.getElementById("contrib-list-container");
  const contribCountLabel = document.getElementById("contrib-count-label");

  function sizedAvatar(url, size) {
    if (!url) return "";
    if (url.includes("size=") || url.includes("s=")) return url;
    return url.includes("?") ? `${url}&s=${size}` : `${url}?s=${size}`;
  }

  function renderContributorsGrid(list) {
    if (!contribContainer) return;
    contribContainer.textContent = "";

    if (!list.length) {
      const empty = document.createElement("p");
      empty.className = "contrib-state-msg";
      empty.innerHTML =
        'All contributors are listed above. View full commit history on <a href="https://github.com/rry0ku/wl-screenrec/graphs/contributors" target="_blank" rel="noopener noreferrer">GitHub</a>.';
      contribContainer.appendChild(empty);
      return;
    }

    const ul = document.createElement("ul");
    ul.className = "contrib-roster";

    for (const person of list) {
      const li = document.createElement("li");
      const link = document.createElement("a");
      link.className = "contrib-person";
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
      meta.className = "contrib-person-meta";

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

  function initContributors() {
    const list = Array.isArray(SYNC_DATA.contributors) ? SYNC_DATA.contributors : [];
    if (!list.length) {
      if (contribCountLabel) contribCountLabel.textContent = "GitHub";
      if (contribContainer) {
        contribContainer.innerHTML =
          '<p class="contrib-state-msg">View all contributors on <a href="https://github.com/rry0ku/wl-screenrec/graphs/contributors" target="_blank" rel="noopener noreferrer">GitHub</a>.</p>';
      }
      return;
    }

    const sorted = [...list].sort((a, b) => (b.contributions || 0) - (a.contributions || 0));
    const byLogin = new Map(sorted.map((p) => [p.login.toLowerCase(), p]));

    const pfpUpstream = document.getElementById("pfp-upstream");
    const pfpGui = document.getElementById("pfp-gui");
    const commitsUpstream = document.getElementById("commits-upstream");
    const commitsUpstreamUnit = document.getElementById("commits-upstream-unit");
    const commitsUpstreamWrap = document.getElementById("commits-upstream-wrap");
    const commitsGui = document.getElementById("commits-gui");
    const commitsGuiUnit = document.getElementById("commits-gui-unit");
    const commitsGuiWrap = document.getElementById("commits-gui-wrap");
    const tallies = document.getElementById("contrib-tallies");
    const tallyPeople = document.getElementById("tally-people");
    const tallyCommits = document.getElementById("tally-commits");

    const upstreamPerson = byLogin.get("rosalyntg") || byLogin.get("russelltg");
    const guiPerson = byLogin.get("rry0ku");

    if (upstreamPerson) {
      if (pfpUpstream instanceof HTMLImageElement) {
        pfpUpstream.src = sizedAvatar(upstreamPerson.avatar_url, 160);
      }
      if (commitsUpstream && commitsUpstreamWrap) {
        commitsUpstream.textContent = String(upstreamPerson.contributions);
        if (commitsUpstreamUnit) {
          commitsUpstreamUnit.textContent =
            upstreamPerson.contributions === 1 ? "commit" : "commits";
        }
        commitsUpstreamWrap.hidden = false;
      }
    }
    if (guiPerson) {
      if (pfpGui instanceof HTMLImageElement) {
        pfpGui.src = sizedAvatar(guiPerson.avatar_url, 160);
      }
      if (commitsGui && commitsGuiWrap) {
        commitsGui.textContent = String(guiPerson.contributions);
        if (commitsGuiUnit) {
          commitsGuiUnit.textContent =
            guiPerson.contributions === 1 ? "commit" : "commits";
        }
        commitsGuiWrap.hidden = false;
      }
    }

    const featuredLogins = new Set(["rosalyntg", "russelltg", "rry0ku"]);
    const community = sorted.filter((p) => !featuredLogins.has(p.login.toLowerCase()));
    const totalCommits = sorted.reduce((sum, p) => sum + (p.contributions || 0), 0);

    if (tallyPeople) tallyPeople.textContent = String(sorted.length);
    if (tallyCommits) tallyCommits.textContent = String(totalCommits);
    if (tallies) tallies.hidden = false;

    if (contribCountLabel) {
      contribCountLabel.textContent = `${community.length} people`;
    }
    renderContributorsGrid(community);
  }

  // 5. Scroll Reveal & Benchmark Bars
  const benchSplit = document.getElementById("bench-meters");
  const revealNodes = Array.from(document.querySelectorAll(".reveal"));

  function revealForHash(hash) {
    if (!hash || !hash.startsWith("#")) return;
    const target = document.querySelector(hash);
    if (!target) return;
    if (target.classList.contains("reveal")) target.classList.add("is-shown");
    target.querySelectorAll(".reveal").forEach((el) => el.classList.add("is-shown"));
    if (target.id === "benchmarks" && benchSplit) {
      benchSplit.classList.add("is-visible");
    }
  }

  document.querySelectorAll('a[href^="#"]').forEach((link) => {
    link.addEventListener("click", () => {
      const href = link.getAttribute("href");
      if (href) revealForHash(href);
    });
  });

  if (window.location.hash) {
    revealForHash(window.location.hash);
  }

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
      { threshold: 0.01, rootMargin: "100px 0px" }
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
        { threshold: 0.05, rootMargin: "60px 0px" }
      );
      benchObs.observe(benchSplit);
    }
  } else {
    revealNodes.forEach((n) => n.classList.add("is-shown"));
    benchSplit?.classList.add("is-visible");
  }

  initReleases();
  initContributors();
})();
