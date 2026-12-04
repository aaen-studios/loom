# An agent's computer on Fedora (docs/computers.md, "Agent computers", "Its system"): as
# Debian's (Containerfile), Xfce on a virtual screen, as Fedora's Xfce spin has it,
# driven the same way. Xfce's PolicyKit agent doesn't start: a container has no
# polkit, so it put up an error at every start.
FROM fedora:42

ENV LANG=C.UTF-8 \
    TZ=Etc/UTC

RUN dnf install -y --setopt=install_weak_deps=False \
        xorg-x11-server-Xvfb xdpyinfo xset xdotool xclip ffmpeg-free dbus-x11 at-spi2-core \
        xfce4-session xfwm4 xfce4-panel xfdesktop xfce4-settings xfce4-terminal Thunar \
        mousepad ristretto xarchiver tumbler adwaita-icon-theme greybird-dark-theme \
        firefox libreoffice-writer libreoffice-calc libreoffice-impress libreoffice-gtk3 \
        liberation-fonts google-noto-sans-fonts google-noto-sans-cjk-fonts google-noto-color-emoji-fonts dejavu-sans-fonts fontconfig \
        sudo shadow-utils ca-certificates curl wget git nano less procps-ng file unzip zip python3 glibc-langpack-en tzdata \
        util-linux iproute \
    && dnf remove -y xfce4-screensaver light-locker xscreensaver 2>/dev/null; \
    dnf clean all \
    && rm -f /etc/xdg/autostart/xfce-polkit.desktop

RUN useradd -m -u 1000 -s /bin/bash agent \
    && echo 'agent ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/agent \
    && chmod 0440 /etc/sudoers.d/agent \
    && mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix

# LibreOffice's profile, made now and marked as run before (LOO-515), as Debian's.
RUN su - agent -c 'soffice --headless --terminate_after_init' \
    && v=$(soffice --version | awk '{print $2}' | cut -d. -f1,2) \
    && sed -i "s#</oor:items>#<item oor:path=\"/org.openoffice.Setup/Product\"><prop oor:name=\"ooSetupLastVersion\" oor:op=\"fuse\"><value>$v</value></prop></item><item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"FirstRun\" oor:op=\"fuse\"><value>false</value></prop></item><item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"ShowTipOfTheDay\" oor:op=\"fuse\"><value>false</value></prop></item></oor:items>#" /home/agent/.config/libreoffice/4/user/registrymodifications.xcu \
    && grep -q ooSetupLastVersion /home/agent/.config/libreoffice/4/user/registrymodifications.xcu

LABEL org.opencontainers.image.title="loom computer (Fedora)" \
      org.opencontainers.image.description="An agent's computer in loom: Fedora, Xfce on a virtual screen"

WORKDIR /home/agent
ENV DISPLAY=:0 \
    LANG=en_US.UTF-8
