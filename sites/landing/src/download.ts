const releasesUrl = 'https://github.com/bobishh/ecky/releases';
const releasesApi = 'https://api.github.com/repos/bobishh/ecky/releases?per_page=30';

interface GitHubRelease {
  tag_name: string;
  draft: boolean;
  prerelease: boolean;
  assets: { name: string; state: string; size: number }[];
}

async function showMacRelease(status: HTMLElement, dmg: HTMLAnchorElement, notes: HTMLAnchorElement) {
  status.textContent = 'Checking GitHub for the Mac installer…';

  try {
    const response = await fetch(releasesApi);
    if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
    const releases: GitHubRelease[] = await response.json();

    for (const release of releases) {
      const tag = release.tag_name;
      if (release.draft || release.prerelease || !/^v\d+\.\d+\.\d+$/.test(tag)) continue;

      const filename = `Ecky-CAD-${tag}-darwin-arm64.dmg`;
      const asset = release.assets.find(({ name, state, size }) => name === filename && state === 'uploaded' && size > 0);
      if (!asset) continue;

      const sizeMiB = (asset.size / 1024 ** 2).toFixed(1);
      status.textContent = `${tag} · ${sizeMiB} MiB`;
      dmg.href = `${releasesUrl}/download/${tag}/${filename}`;
      notes.href = `${releasesUrl}/tag/${tag}`;
      dmg.hidden = false;
      notes.hidden = false;
      return;
    }

    status.textContent = 'The Mac installer has not been published yet.';
  } catch {
    status.textContent = 'Release information is unavailable. Check GitHub for the Mac installer.';
  }
}

const releaseStatus = document.getElementById('release-status');
const dmg = document.getElementById('dmg');
const notes = document.getElementById('release-notes');

if (releaseStatus && dmg instanceof HTMLAnchorElement && notes instanceof HTMLAnchorElement) {
  void showMacRelease(releaseStatus, dmg, notes);
}
