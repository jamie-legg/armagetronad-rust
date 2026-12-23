/* Lua 5.4 for plugins, compiled as one file (see README.txt), and all that touches it.
 *
 * An error in Lua jumps back to the last lua_pcall. No Rust code may lie in between, so Rust never
 * calls Lua itself: it gets plain values, answers with a list of bytes, and this file does the rest. */
#include <stddef.h>
static void tick( size_t cost );
#define l_tick( cost ) tick( cost )

#define LUA_CORE
#define LUA_LIB
#include "lprefix.h"
#include <ctype.h>
#include <errno.h>
#include <float.h>
#include <limits.h>
#include <locale.h>
#include <math.h>
#include <setjmp.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "luaconf.h"
#undef LUAI_FUNC
#undef LUAI_DDEC
#undef LUAI_DDEF
#undef LUA_API
#define LUAI_FUNC static
#define LUAI_DDEC( def )
#define LUAI_DDEF static
#define LUA_API static

#include "lzio.c"
#include "lctype.c"
#include "lopcodes.c"
#include "lmem.c"
#include "lundump.h"
/* scripts are source text only */
static LClosure * luaU_undump( lua_State * L, ZIO * z, const char * n ) { (void)z; (void)n; luaD_throw( L, LUA_ERRSYNTAX ); return 0; }
static int luaU_dump( lua_State * L, const Proto * p, lua_Writer w, void * d, int s ) { (void)L; (void)p; (void)w; (void)d; (void)s; return 1; }
#include "ldebug.c"
#include "ltm.c"
#include "lfunc.c"
#include "lobject.c"
#include "lstring.c"
#include "lstate.c"
#include "ltable.c"
#include "lgc.c"
#include "llex.c"
#include "lcode.c"
#include "lparser.c"
#include "ldo.c"
#include "lvm.c"
#include "lapi.c"
#include "lauxlib.c"
#include "lbaselib.c"
#include "lmathlib.c"
#include "lstrlib.c"
#include "ltablib.c"

/* ------------------------------------------------------------------------------------ limits
 * Time: Lua calls back every CHECK instructions, and the loops inside its libraries charge what they do
 * (l_tick), as do large allocations and the client's own functions. Each time that adds up, the clock is
 * read. A call is over its time when the clock says so and it has done real work, so a short script that
 * Windows happened to put aside is not blamed for it. The clock alone, far over the time, is for a loop
 * that does not charge.
 * Memory: the allocator says no, and remembers that it did.
 * Either way the script is marked, and from then on every instruction raises again: a pcall around it only
 * gets the script to the next one. */
enum { CHECK = 100, REAL_WORK = 100000, FAR_OVER = 60, MEMORY = 32000000 };
enum { NONE, ERROR, NO_MEMORY, NO_TIME };

typedef struct {
    lua_State * L;
    size_t memory, work, owed;
    double start, limit, spent;
    int depth, every, refused, why;
    char reason[304];
} Script;
typedef struct { int type; double n; const char * s; size_t len; } Val;
enum { V_NIL, V_BOOL, V_NUM, V_STR, V_FN, V_JSON };

/* the client's side: function `id`, its arguments, and where the answer lies. -1: an error, the answer is its text */
extern int rcl_api( int id, const Val * args, int n, const unsigned char ** out, size_t * len );
extern double rcl_now( void );

static Script * current;            /* the script being run; there is only ever one */

static void hook( lua_State * L, lua_Debug * d );
/* lua_sethook goes through every running function, so only when it changes something */
static void hook_every( Script * s, int n ) {
    if ( n == s->every ) return;
    s->every = n;
    lua_sethook( s->L, n ? hook : 0, n ? LUA_MASKCOUNT : 0, n );
}
static void limits( Script * s, size_t work ) {
    s->work += work + s->owed;
    s->owed = 0;
    if ( s->why == NONE ) {
        double const taken = rcl_now() - s->start;
        if ( taken > s->limit && ( s->work > REAL_WORK || taken > s->limit * FAR_OVER ) ) s->why = NO_TIME;
    }
    hook_every( s, s->why == NONE ? CHECK : 1 );
    if ( s->why != NONE ) luaL_error( s->L, "stopped" );
}
static void hook( lua_State * L, lua_Debug * d ) { (void)d; if ( current && current->L == L ) limits( current, CHECK ); }
static void tick( size_t cost ) { if ( current && ( current->owed += cost ) >= CHECK ) limits( current, 0 ); }

static void * alloc( void * user, void * old, size_t was, size_t size ) {
    Script * const s = user;
    void * got;
    if ( !old ) was = 0;            /* Lua passes a type there */
    if ( size == 0 ) { free( old ); s->memory -= was; return 0; }
    if ( size > was ) {
        /* the client's own few pushes between calls always get theirs: nothing would catch an error there */
        if ( s->depth > 0 && s->memory + ( size - was ) > MEMORY ) {
            /* Lua collects its garbage and asks once more */
            if ( s->why == NONE && ( s->refused || size > MEMORY ) ) s->why = NO_MEMORY;
            s->refused = 1;
            return 0;
        }
        s->owed += ( size - was ) / 64;
        /* nothing may raise in here, so have the next instruction look at it */
        if ( s->owed >= CHECK && s->depth > 0 ) hook_every( s, 1 );
    }
    got = realloc( old, size );
    if ( got ) s->memory += size - was;
    if ( size > was ) s->refused = 0;
    return got;
}
static int on_panic( lua_State * L ) { (void)L; return 0; }

/* setmetatable without __gc and __mode: finalizers run where no limit reaches them, and weak tables can
 * make the collector's work quadratic */
static int set_metatable( lua_State * L ) {
    static char const * const refused[] = { "__gc", "__mode" };
    int const type = lua_type( L, 2 );
    int i;
    luaL_checktype( L, 1, LUA_TTABLE );
    luaL_argexpected( L, type == LUA_TNIL || type == LUA_TTABLE, 2, "nil or table" );
    if ( luaL_getmetafield( L, 1, "__metatable" ) != LUA_TNIL ) return luaL_error( L, "cannot change a protected metatable" );
    for ( i = 0; type == LUA_TTABLE && i < 2; ++i ) {
        lua_pushstring( L, refused[i] );
        if ( lua_rawget( L, 2 ) != LUA_TNIL ) return luaL_error( L, "%s is not available", refused[i] );
        lua_pop( L, 1 );
    }
    lua_settop( L, 2 );
    lua_setmetatable( L, 1 );
    return 1;
}

/* ---------------------------------------------------------------- values from and to the client */

/* A table goes over as JSON text. There is one buffer for it, kept: an error may jump out at any time. */
static char * text;
static size_t text_len, text_room;
static void put( lua_State * L, const char * s, size_t n ) {
    if ( text_len + n > 1000000 ) luaL_error( L, "the table is too large" );
    if ( text_len + n > text_room ) {
        size_t const room = ( text_len + n ) * 2 + 1000;
        char * const t = realloc( text, room );
        if ( !t ) luaL_error( L, "no memory" );
        text = t; text_room = room;
    }
    memcpy( text + text_len, s, n );
    text_len += n;
}
static void put_string( lua_State * L, const char * s, size_t n ) {
    size_t i;
    tick( n / 4 );
    put( L, "\"", 1 );
    for ( i = 0; i < n; ++i ) {
        unsigned char const c = s[i];
        char b[8];
        if ( c < 32 || c == '"' || c == '\\' || c > 126 ) put( L, b, sprintf( b, "\\u%04x", c ) ); else put( L, s + i, 1 );
    }
    put( L, "\"", 1 );
}
static void put_value( lua_State * L, int at, int deep ) {
    size_t len;
    const char * s;
    char b[40];
    tick( 20 );
    if ( deep > 20 ) luaL_error( L, "the table is too deep, or contains itself" );
    luaL_checkstack( L, 4, 0 );
    switch ( lua_type( L, at ) ) {
    case LUA_TNIL: put( L, "null", 4 ); return;
    case LUA_TBOOLEAN: if ( lua_toboolean( L, at ) ) put( L, "true", 4 ); else put( L, "false", 5 ); return;
    case LUA_TNUMBER:
        if ( lua_isinteger( L, at ) ) { put( L, b, sprintf( b, "%lld", (long long)lua_tointeger( L, at ) ) ); return; }
        if ( !( fabs( lua_tonumber( L, at ) ) < 1e300 ) ) luaL_error( L, "a number is out of range" );
        put( L, b, sprintf( b, "%.17g", lua_tonumber( L, at ) ) );
        return;
    case LUA_TSTRING: s = lua_tolstring( L, at, &len ); put_string( L, s, len ); return;
    case LUA_TTABLE: break;
    default: luaL_error( L, "a %s cannot be sent or kept", luaL_typename( L, at ) );
    }
    at = lua_absindex( L, at );
    {
        lua_Unsigned const n = lua_rawlen( L, at );
        lua_Unsigned i;
        int first = 1;
        lua_pushnil( L );
        if ( n > 0 || !lua_next( L, at ) ) {
            if ( n > 0 ) lua_pop( L, 1 );
            put( L, "[", 1 );
            for ( i = 1; i <= n; ++i ) {
                if ( i > 1 ) put( L, ",", 1 );
                lua_rawgeti( L, at, i );
                put_value( L, -1, deep + 1 );
                lua_pop( L, 1 );
            }
            put( L, "]", 1 );
            return;
        }
        put( L, "{", 1 );
        do {
            if ( lua_type( L, -2 ) != LUA_TSTRING ) luaL_error( L, "a table has either 1, 2, 3 or names" );
            if ( !first ) put( L, ",", 1 );
            first = 0;
            s = lua_tolstring( L, -2, &len );
            put_string( L, s, len );
            put( L, ":", 1 );
            put_value( L, -1, deep + 1 );
            lua_pop( L, 1 );
        } while ( lua_next( L, at ) );
        put( L, "}", 1 );
    }
}

/* the client's answer: n t f, d and 8 bytes, i and 8 bytes, s and 4 bytes of length and the text, { a new
 * table, = the last two are a name and its value in the table below them, + the last one is added to a list */
static int push( lua_State * L, const unsigned char * p, size_t len ) {
    const unsigned char * const end = p + len;
    int const top = lua_gettop( L );
    while ( p < end ) {
        double d; long long i; unsigned n;
        luaL_checkstack( L, 4, "a value is too deep" );
        tick( 5 );
        switch ( *p++ ) {
        case 't': lua_pushboolean( L, 1 ); break;
        case 'f': lua_pushboolean( L, 0 ); break;
        case 'd': memcpy( &d, p, 8 ); p += 8; lua_pushnumber( L, d ); break;
        case 'i': memcpy( &i, p, 8 ); p += 8; lua_pushinteger( L, i ); break;
        case 's': memcpy( &n, p, 4 ); p += 4; tick( n / 16 ); lua_pushlstring( L, (const char *)p, n ); p += n; break;
        case '{': lua_newtable( L ); break;
        case '=': lua_rawset( L, -3 ); break;
        case '+': lua_rawseti( L, -2, (lua_Integer)lua_rawlen( L, -2 ) + 1 ); break;
        default: lua_pushnil( L );
        }
    }
    return lua_gettop( L ) - top;
}

static int api( lua_State * L ) {
    Val v[8];
    const unsigned char * out = 0;
    size_t len = 0;
    int const n = lua_gettop( L );
    int i, got, table = 0;
    if ( n > 8 ) return luaL_error( L, "too many arguments" );
    tick( 50 );
    for ( i = 0; i < n; ++i ) {
        v[i].type = V_NIL; v[i].n = 0; v[i].s = 0; v[i].len = 0;
        switch ( lua_type( L, i + 1 ) ) {
        case LUA_TBOOLEAN: v[i].type = V_BOOL; v[i].n = lua_toboolean( L, i + 1 ); break;
        case LUA_TNUMBER: v[i].type = V_NUM; v[i].n = lua_tonumber( L, i + 1 ); break;
        case LUA_TSTRING: v[i].type = V_STR; v[i].s = lua_tolstring( L, i + 1, &v[i].len ); break;
        case LUA_TFUNCTION: v[i].type = V_FN; lua_pushvalue( L, i + 1 ); v[i].n = luaL_ref( L, LUA_REGISTRYINDEX ); break;
        case LUA_TTABLE:
            if ( table ) return luaL_error( L, "one table is enough" );
            table = 1; text_len = 0;
            put_value( L, i + 1, 0 );
            v[i].type = V_JSON; v[i].len = text_len;
            break;
        case LUA_TNIL: break;
        default: return luaL_argerror( L, i + 1, "not something the client takes" );
        }
    }
    for ( i = 0; i < n; ++i ) if ( v[i].type == V_JSON ) v[i].s = text;
    got = rcl_api( (int)lua_tointeger( L, lua_upvalueindex( 1 ) ), v, n, &out, &len );
    tick( len / 16 );
    if ( got >= 0 ) return push( L, out, len );
    luaL_where( L, 1 );
    lua_pushlstring( L, (const char *)out, len );
    lua_concat( L, 2 );
    return lua_error( L );
}

/* --------------------------------------------------------------------------- called from Rust */

void rcl_lua_free( Script * s ) { if ( s ) { if ( s->L ) lua_close( s->L ); free( s ); } }

static int open_all( lua_State * L ) {
    static char const * const base[] = { "collectgarbage", "dofile", "loadfile", "load", "print", "warn", "xpcall", "_VERSION", 0 };
    static char const * const strings[] = { "dump", "pack", "packsize", "unpack", 0 };
    int i;
    luaL_requiref( L, LUA_GNAME, luaopen_base, 1 );
    luaL_requiref( L, LUA_STRLIBNAME, luaopen_string, 1 );
    luaL_requiref( L, LUA_TABLIBNAME, luaopen_table, 1 );
    luaL_requiref( L, LUA_MATHLIBNAME, luaopen_math, 1 );
    lua_settop( L, 0 );
    for ( i = 0; base[i]; ++i ) { lua_pushnil( L ); lua_setglobal( L, base[i] ); }
    lua_getglobal( L, LUA_STRLIBNAME );
    for ( i = 0; strings[i]; ++i ) { lua_pushnil( L ); lua_setfield( L, -2, strings[i] ); }
    lua_pushcfunction( L, set_metatable );
    lua_setglobal( L, "setmetatable" );
    /* luaL_requiref keeps every library where only package and debug could reach it */
    lua_pushnil( L );
    lua_setfield( L, LUA_REGISTRYINDEX, LUA_LOADED_TABLE );
    return 0;
}
Script * rcl_lua_new( void ) {
    Script * const s = calloc( 1, sizeof( Script ) );
    if ( !s ) return 0;
    s->L = lua_newstate( alloc, s );
    if ( s->L ) {
        lua_atpanic( s->L, on_panic );
        lua_pushcfunction( s->L, open_all );
        if ( lua_pcall( s->L, 0, 0, 0 ) == LUA_OK ) return s;
    }
    rcl_lua_free( s );
    return 0;
}

/* table.name, or name alone, becomes the client's function `id`, or the text `value` */
static int define( lua_State * L ) {
    const char * const table = lua_touserdata( L, 1 ), * const name = lua_touserdata( L, 2 ), * const value = lua_touserdata( L, 4 );
    lua_pushglobaltable( L );
    if ( table ) {
        if ( lua_getfield( L, -1, table ) != LUA_TTABLE ) {
            lua_pop( L, 1 );
            lua_newtable( L );
            lua_pushvalue( L, -1 );
            lua_setfield( L, -3, table );
        }
    }
    if ( value ) lua_pushstring( L, value );
    else { lua_pushvalue( L, 3 ); lua_pushcclosure( L, api, 1 ); }
    lua_setfield( L, -2, name );
    return 0;
}
int rcl_lua_define( Script * s, const char * table, const char * name, int id, const char * value ) {
    lua_State * const L = s->L;
    int ok;
    lua_pushcfunction( L, define );
    lua_pushlightuserdata( L, (void *)table );
    lua_pushlightuserdata( L, (void *)name );
    lua_pushinteger( L, id );
    lua_pushlightuserdata( L, (void *)value );
    ok = lua_pcall( L, 4, 0, 0 ) == LUA_OK;
    lua_settop( L, 0 );
    return ok;
}

/* false: the script is stopped for good, and `reason` says why */
static int run( Script * s, int args, double seconds, int compile, const char * code, size_t len, const char * name ) {
    lua_State * const L = s->L;
    int result;
    double taken, most;
    size_t n = 0;
    const char * t;
    if ( s->why != NONE || current ) { lua_settop( L, 0 ); return 0; }
    current = s;
    ++s->depth;
    s->work = s->owed = 0;
    s->limit = seconds;
    s->start = rcl_now();
    hook_every( s, CHECK );
    result = compile ? luaL_loadbufferx( L, code, len, name, "t" ) : LUA_OK;
    if ( result == LUA_OK ) result = lua_pcall( L, args, 1, 0 );
    hook_every( s, 0 );
    /* a call that took far longer than its work explains was held up by the machine, not by the script */
    taken = rcl_now() - s->start;
    most = .0002 + ( s->work + s->owed ) * 1e-7;
    s->spent += taken < most ? taken : most;
    --s->depth;
    current = 0;
    if ( result == LUA_OK && s->why == NONE ) return 1;
    if ( s->why == NONE ) s->why = result == LUA_ERRMEM ? NO_MEMORY : ERROR;
    t = s->why == NO_MEMORY ? "it used more than 32 MB of memory" : s->why == NO_TIME ? "it ran for too long" :
        lua_type( L, -1 ) == LUA_TSTRING ? lua_tolstring( L, -1, &n ) : "error without a message";
    if ( !n ) n = strlen( t );
    if ( n > 300 ) n = 300;
    memcpy( s->reason, t, n );
    s->reason[n] = 0;
    lua_settop( L, 0 );
    return 0;
}
int rcl_lua_load( Script * s, const char * code, size_t len, const char * name, double seconds ) {
    int const ok = run( s, 0, seconds, 1, code, len, name );
    lua_settop( s->L, 0 );
    return ok;
}
/* past any metatable the script gave its globals: that would run outside of a call */
static int find( Script * s, const char * function ) {
    lua_State * const L = s->L;
    int has;
    if ( s->why != NONE || current ) return 0;
    lua_settop( L, 0 );
    lua_pushglobaltable( L );
    lua_pushstring( L, function );
    has = lua_rawget( L, -2 ) == LUA_TFUNCTION;
    lua_remove( L, 1 );
    if ( !has ) lua_settop( L, 0 );
    return has;
}
int rcl_lua_has( Script * s, const char * function ) { int const h = find( s, function ); if ( !current ) lua_settop( s->L, 0 ); return h; }
/* Calls a global function, or with no name the one kept under `ref`. What it returned is good until the next call. */
int rcl_lua_call( Script * s, const char * function, int ref, const Val * args, int n, double seconds, Val * out ) {
    lua_State * const L = s->L;
    int i;
    out->type = V_NIL; out->n = 0; out->s = 0; out->len = 0;
    if ( s->why != NONE || current ) return 0;
    if ( function ) { if ( !find( s, function ) ) return 1; }
    else { lua_settop( L, 0 ); if ( lua_rawgeti( L, LUA_REGISTRYINDEX, ref ) != LUA_TFUNCTION ) { lua_settop( L, 0 ); return 1; } }
    for ( i = 0; i < n; ++i ) {
        if ( args[i].type == V_BOOL ) lua_pushboolean( L, args[i].n != 0 );
        else if ( args[i].type == V_NUM ) { if ( args[i].n == floor( args[i].n ) && fabs( args[i].n ) < 1e15 ) lua_pushinteger( L, (lua_Integer)args[i].n ); else lua_pushnumber( L, args[i].n ); }
        else if ( args[i].type == V_STR ) lua_pushlstring( L, args[i].s, args[i].len );
        else lua_pushnil( L );
    }
    if ( !run( s, n, seconds, 0, 0, 0, 0 ) ) return 0;
    if ( lua_type( L, 1 ) == LUA_TBOOLEAN ) { out->type = V_BOOL; out->n = lua_toboolean( L, 1 ); }
    else if ( lua_type( L, 1 ) == LUA_TSTRING ) { out->type = V_STR; out->s = lua_tolstring( L, 1, &out->len ); }
    return 1;
}
void rcl_lua_unref( Script * s, int ref ) { if ( !current ) luaL_unref( s->L, LUA_REGISTRYINDEX, ref ); }
const char * rcl_lua_reason( Script * s ) { return s->reason; }
int rcl_lua_why( Script * s ) { return s->why; }
double rcl_lua_spent( Script * s ) { return s->spent; }
size_t rcl_lua_memory( Script * s ) { return s->memory; }
