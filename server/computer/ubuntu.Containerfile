# An agent's computer on Ubuntu (docs/computers.md, "Agent computers", "Its system"): as
# Debian's (Containerfile), Xfce on a virtual screen with Ubuntu's look, driven
# the same way. Ubuntu's Firefox is a snap, which can't run in a container, so
# it's Mozilla's own package.
FROM ubuntu:24.04

ENV DEBIAN_FRONTEND=noninteractive \
    LANG=C.UTF-8 \
    TZ=Etc/UTC

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl gnupg \
    && install -d -m 0755 /etc/apt/keyrings \
    && curl -fsSL https://packages.mozilla.org/apt/repo-signing-key.gpg -o /etc/apt/keyrings/packages.mozilla.org.asc \
    && echo "deb [signed-by=/etc/apt/keyrings/packages.mozilla.org.asc] https://packages.mozilla.org/apt mozilla main" > /etc/apt/sources.list.d/mozilla.list \
    && printf 'Package: *\nPin: origin packages.mozilla.org\nPin-Priority: 1000\n' > /etc/apt/preferences.d/mozilla \
    && apt-get update \
    && apt-get install -y --no-install-recommends \
        xvfb x11-utils x11-xserver-utils xdotool xclip ffmpeg dbus-x11 at-spi2-core iproute2 \
        xfce4-session xfwm4 xfce4-panel xfdesktop4 xfce4-settings xfce4-terminal thunar \
        mousepad ristretto xarchiver tumbler yaru-theme-gtk yaru-theme-icon greybird-gtk-theme \
        firefox libreoffice-writer libreoffice-calc libreoffice-impress libreoffice-gtk3 \
        fonts-ubuntu fonts-liberation fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji fonts-dejavu fontconfig \
        sudo wget git nano less procps file unzip zip python3 locales tzdata \
    && apt-get purge -y xfce4-screensaver light-locker xscreensaver 2>/dev/null; \
    rm -rf /var/lib/apt/lists/* \
    && locale-gen en_US.UTF-8

# Ubuntu's image has a user 1000 already, `ubuntu`: the agent takes its place.
RUN userdel -r ubuntu 2>/dev/null; \
    useradd -m -u 1000 -s /bin/bash agent \
    && echo 'agent ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/agent \
    && chmod 0440 /etc/sudoers.d/agent \
    && mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix

# Ubuntu's look on Xfce: Yaru, and Ubuntu's font. It's the system's default, not
# the home folder's, since a computer that changes system keeps its home.
RUN mkdir -p /etc/xdg/xfce4/xfconf/xfce-perchannel-xml \
    && printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' \
        '<channel name="xsettings" version="1.0"><property name="Net" type="empty">' \
        '<property name="ThemeName" type="string" value="Yaru"/><property name="IconThemeName" type="string" value="Yaru"/>' \
        '</property><property name="Gtk" type="empty"><property name="FontName" type="string" value="Ubuntu 11"/></property></channel>' \
        > /etc/xdg/xfce4/xfconf/xfce-perchannel-xml/xsettings.xml

# LibreOffice's profile, made now and marked as run before (LOO-515), as Debian's.
RUN su - agent -c 'soffice --headless --terminate_after_init' \
    && v=$(soffice --version | awk '{print $2}' | cut -d. -f1,2) \
    && sed -i "s#</oor:items>#<item oor:path=\"/org.openoffice.Setup/Product\"><prop oor:name=\"ooSetupLastVersion\" oor:op=\"fuse\"><value>$v</value></prop></item><item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"FirstRun\" oor:op=\"fuse\"><value>false</value></prop></item><item oor:path=\"/org.openoffice.Office.Common/Misc\"><prop oor:name=\"ShowTipOfTheDay\" oor:op=\"fuse\"><value>false</value></prop></item></oor:items>#" /home/agent/.config/libreoffice/4/user/registrymodifications.xcu \
    && grep -q ooSetupLastVersion /home/agent/.config/libreoffice/4/user/registrymodifications.xcu

LABEL org.opencontainers.image.title="loom computer (Ubuntu)" \
      org.opencontainers.image.description="An agent's computer in loom: Ubuntu, Xfce on a virtual screen"

WORKDIR /home/agent
ENV DISPLAY=:0 \
    LANG=en_US.UTF-8
