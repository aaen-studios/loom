// The site's fixed facts, in one place.

/** The site's one address. */
export const ORIGIN = 'https://loom.rip';

/** loom's repository. */
export const GITHUB = 'https://github.com/aaen-studios/loom';

/** The user guides, which stay on GitHub. */
export const GUIDES = `${GITHUB}/tree/main/site/docs`;

/** The newest release's files, through loom.rip, which counts each download and sends it on to the release (stats/README.md): each stays the newest without the site being built again. */
export const DOWNLOAD = `${ORIGIN}/download`;

/** The desktop apps' downloads in a release: Windows' installer, the Mac's disk image and Linux's AppImage, for x86_64 and for Arm. */
export const WINDOWS_APP = 'loom-setup.exe';
export const MAC_APP = 'loom-mac.dmg';
export const LINUX_APP = 'loom-linux-x86_64.AppImage';
export const LINUX_ARM_APP = 'loom-linux-aarch64.AppImage';

/** What a server runs to install loom: the newest release's script, through loom.rip. */
export const INSTALL = `curl -fsSL ${DOWNLOAD}/install.sh | sudo sh`;

/** The Docker image, and the command that runs it. */
export const IMAGE = 'ghcr.io/aaen-studios/loom';
export const DOCKER = `docker run -d --name loom -p 127.0.0.1:8790:8790 -v loom-data:/data ${IMAGE}`;

/** The studio, for the footer's credit and the structured data. */
export const STUDIO = { name: 'Aaen Studios', url: 'https://aaen.studio/' };

/** The iPhone app's public TestFlight link, the only way to get it until it's on the App Store. */
export const TESTFLIGHT = 'https://testflight.apple.com/join/WEZXwdPC';
