# Packs the folder that release.sh has filled; nothing is built here.
Name:           kanisub
Version:        %{version}
Release:        1
Summary:        Edit, time and translate subtitles
# The program, and FFmpeg beside it. The rest is in the licences folder.
License:        Apache-2.0 AND LGPL-3.0-or-later AND ISC
Vendor:         KaniSub contributors
Requires:       gtk4 >= 4.14
Recommends:     xdg-desktop-portal
Recommends:     font(:lang=th)

# The private part of glibc that the FFmpeg here has a name of is not asked for.
# FFmpeg and libass are for KaniSub alone: no other package gets them from
# here, and these are not to be looked for elsewhere.
%global __provides_exclude_from ^/usr/lib/kanisub/.*$
%global __requires_exclude ^lib(avcodec|avformat|avutil|swresample)\\.so.*$|GLIBC_PRIVATE
%global debug_package %{nil}
%global __os_install_post %{nil}
%global _build_id_links none

%description
KaniSub is a subtitle editor: it opens ASS, SSA and SRT, times lines against
the waveform, plays the video with the subtitles on it, and shows a
translation beside its original. In Thai and English.

%description -l th
KaniSub เป็นโปรแกรมแก้ไขซับ เปิดไฟล์ ASS, SSA และ SRT
จับเวลากับคลื่นเสียง เล่นวิดีโอพร้อมซับบนภาพ และแสดงคำแปลข้างต้นฉบับ
มีหน้าจอภาษาไทยและอังกฤษ

%install
cp -a %{stage}/. %{buildroot}/

%files
/usr/bin/kanisub
%dir /usr/lib/kanisub
/usr/lib/kanisub/kanisub
/usr/lib/kanisub/ffmpeg
/usr/lib/kanisub/libass
%license /usr/lib/kanisub/licences
/usr/share/applications/io.github.steper158x.KaniSub.desktop
/usr/share/metainfo/io.github.steper158x.KaniSub.metainfo.xml
/usr/share/icons/hicolor/*/apps/io.github.steper158x.KaniSub.*
