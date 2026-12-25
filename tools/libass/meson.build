# libass and FriBidi as the two DLLs KaniSub loads. fetch.ps1 puts the sources
# in subprojects/ and runs this. FreeType and HarfBuzz go into libass's DLL;
# FriBidi is under the LGPL and stays one of its own, for anyone to replace.
project('kanisub-libass', 'c', 'cpp', meson_version: '>=1.4')
dependency('fribidi', fallback: ['fribidi', 'libfribidi_dep'])
dependency('freetype2', fallback: ['freetype', 'freetype_dep'])
dependency('harfbuzz', fallback: ['harfbuzz', 'libharfbuzz_dep'])
subproject('libass')
