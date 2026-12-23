Lua 5.4.9, https://www.lua.org/ftp/lua-5.4.9.tar.gz
sha256 2335b6c582a52654f94612bf10d2f4672805d05329aa6568b1d8cd9e5c6fb8e6
MIT licence, at the end of lua.h.

Only the parts a plugin's script can reach are here: the core and the base,
string, table and math libraries. There is no reader for precompiled chunks.
shim.c compiles it all as one file, for ../../build.rs.

Changed by RCL, each place marked "RCL:": loops in ltablib.c and lstrlib.c that
can run long without running any Lua code call l_tick, so a script's time limit
stops them too; the string buffer in lauxlib.c collects garbage before it gives
up, as all other allocations do.
