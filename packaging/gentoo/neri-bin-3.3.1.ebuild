# neri from the release's ready binaries (tools/dist.sh). From source: ./install.sh on Gentoo.
EAPI=8

DESCRIPTION="Lightweight pixel-art Wayland desktop for the niri compositor"
HOMEPAGE="https://github.com/HamzaAkramv15/neri"
SRC_URI="https://github.com/HamzaAkramv15/neri/releases/download/v${PV}/neri-${PV}-x86_64-linux.tar.gz"
S="${WORKDIR}/neri-${PV}-x86_64-linux"

LICENSE="MIT OFL-1.1"
SLOT="0"
KEYWORDS="~amd64"
IUSE="+files +view +play +shot greet"
RESTRICT="strip"
QA_PREBUILT="usr/bin/* usr/libexec/neri/*"

RDEPEND="
	gui-wm/niri
	sys-libs/pam
	sys-auth/polkit
	x11-libs/libxkbcommon
	play? ( media-video/mpv )
	shot? ( gui-apps/grim )
	greet? ( gui-libs/greetd )
"

src_install() {
	local p
	./stage.sh --prefix /usr --destdir "${D}" --managed --only neri-shell || die
	for p in files view play shot greet; do
		use "${p}" && { ./stage.sh --prefix /usr --destdir "${D}" --managed --only "neri-${p}" || die; }
	done
}
