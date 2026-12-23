# Builds the original client, and its server for the tests, the way the benchmarks use them.
#   C:\msys64\usr\bin\bash.exe tools/bench/build-original.sh [folder]      (default: ../rcl-bench beside this repository)
# Needs MSYS2 with: base-devel git autotools mingw-w64-x86_64-{gcc,sdl12-compat,SDL_image,libxml2,libpng,pkgconf} and python.
# ORIGINAL.md says what original.patch changes and why.
set -e
export PATH=/mingw64/bin:/usr/bin:/c/Windows/system32 MSYSTEM=MINGW64
here=$(cd "$(dirname "$0")" && pwd); to=$(mkdir -p "${1:-$here/../../../rcl-bench}" && cd "${1:-$here/../../../rcl-bench}" && pwd)
repo=https://github.com/ArmagetronAd/armagetronad; commit=3a04af0ec8fcb4fd8b82e0177badac2ad6b57816 # branch hack-0.2.8-sty+ct+ap
cd "$to"
if [ ! -d source ]; then
  git clone -c core.autocrlf=false --no-checkout --filter=blob:none $repo source
  cd source; git checkout -q $commit; git apply --index "$here/original.patch"; cd ..
fi
cd source; [ -f configure ] || { echo 'm4_define(AUTOMATIC_VERSION,[0.2.9.1_bench])' > version.m4; mv batch/make/version batch/make/version.off; bash bootstrap.sh > ../bootstrap.log 2>&1; mv batch/make/version.off batch/make/version; }
cd ..
off="--disable-restoreold --enable-automakedefaults --disable-useradd --disable-sysinstall --disable-initscripts --disable-uninstall --disable-etc --disable-games --disable-music"
flags="-O2 -std=gnu++14 -fpermissive -w -fno-access-control -DGetUserName=GetUserNameA -DSearchPath=SearchPathA"
libs="-Wl,--end-group -lpthread -lxml2 -lwsock32 -lws2_32 -lshell32 -lgdi32 -lwinmm -ldxguid"
export CPATH=$to/source/src/render:$to/source/src/ui CPPFLAGS="-I/mingw64/include/SDL" ac_cv_lib_glu32_gluBuild3DMipmaps=yes
export PKG_CONFIG_PATH=/mingw64/lib/pkgconfig
build() { # name, configure's extra options, libraries before the shared ones
  mkdir -p build-$1/tmp; cd build-$1; export TMP=$PWD/tmp TEMP=$PWD/tmp TMPDIR=$PWD/tmp
  [ -f config.status ] || ../source/configure --build=x86_64-w64-mingw32 --host=x86_64-w64-mingw32 --prefix="$PWD/install" $off $2 > configure.log 2>&1 || { tail -20 configure.log; exit 1; }
  nice -n 19 make -k -C src -j${JOBS:-4} CXXFLAGS="$flags" LIBS="$3 $libs" > make.log 2>&1 || true
  make -C resource included >> make.log 2>&1 || true; make -C config >> make.log 2>&1 || true
  grep -nE 'error:|undefined reference' make.log | head || true; cd ..
}
parts="-Wl,--start-group libtron.a libenginecore.a libengine.a libnetwork.a libui.a librender.a libtools.a"
build client "" "-lmingw32 -lSDLmain $parts $(echo -Wl,--end-group) -lSDL_image -lSDL -lpng -lopengl32 -lglu32 -Wl,--start-group"
build server "--enable-dedicated" "$parts"
for k in client server; do
  exe=$(ls build-$k/src/armagetronad*_main.exe 2>/dev/null | head -1); [ -n "$exe" ] || { echo "no $k was built, see build-$k/make.log"; exit 1; }
  rm -rf $k; mkdir -p $k/data; cp "$exe" $k/original.exe; strip $k/original.exe
  ldd $k/original.exe | awk '$3 ~ /^\/mingw64/ {print $3}' | sort -u | while read f; do cp "$f" $k/; done
  [ $k = server ] || cp /mingw64/bin/SDL2.dll $k/ # sdl12-compat loads it by itself
  for d in config language models resource sound textures; do cp -r source/$d $k/data/; done
  # what configure and make filled in
  for d in config language resource; do cp -r build-$k/$d/. $k/data/$d/; done
  rm -rf $k/data/resource/proto; find $k/data -name 'Makefile*' -o -name '*.in' -o -name '*.py' -o -name '.gitignore' | xargs -d '\n' rm -f
  ls -l $k/original.exe
done
