/*
  Ergänzungen, damit sich WebView2LoaderStatic.lib (mit MSVC übersetzt) beim Bau mit der GNU-Toolchain
  (x86_64-pc-windows-gnu, MinGW-w64) statisch einbinden lässt: C++-Speicheroperatoren, std::nothrow,
  Initialisierung statischer Variablen und Stack-Cookie (new[], delete[] und der Control-Flow-Guard-Aufruf
  kommen aus MinGW-w64).
  Wird nur beim Cross-Build verwendet (build/build_gnu.sh); der Bau mit build.cmd (MSVC) braucht sie nicht.
*/
    .text

/* void* operator new(size_t, const std::nothrow_t&) */
    .globl "??2@YAPEAX_KAEBUnothrow_t@std@@@Z"
"??2@YAPEAX_KAEBUnothrow_t@std@@@Z":
    jmp     malloc

/* void operator delete(void*, size_t) */
    .globl "??3@YAXPEAX_K@Z"
"??3@YAXPEAX_K@Z":
    jmp     free

/* Stack-Cookie: Vergleich mit __security_cookie, bei Abweichung Programmabbruch */
    .globl  __security_check_cookie
__security_check_cookie:
    cmpq    __security_cookie(%rip), %rcx
    jne     1f
    ret
1:  sub     $40, %rsp
    call    abort

/* Thread-sichere Initialisierung statischer Variablen (vereinfacht; der Loader läuft im Hauptthread).
   Wächter: 0 = noch nicht initialisiert, -1 = wird gerade initialisiert, > 0 = fertig */
    .globl  _Init_thread_header
_Init_thread_header:
    movl    (%rcx), %eax
    testl   %eax, %eax
    jne     2f
    movl    $-1, (%rcx)
2:  ret

    .globl  _Init_thread_footer
_Init_thread_footer:
    movl    wv2_init_epoch(%rip), %eax
    addl    $1, %eax
    movl    %eax, wv2_init_epoch(%rip)
    movl    %eax, (%rcx)
    ret

    .data
    .balign 8
    .globl  __security_cookie
__security_cookie:
    .quad   0x00002B992DDFA232
    .globl  "?nothrow@std@@3Unothrow_t@1@B"
"?nothrow@std@@3Unothrow_t@1@B":
    .byte   0
    .balign 4
wv2_init_epoch:
    .long   0

/* Thread-lokale Epoche (MSVC: _Init_thread_epoch, Startwert INT_MIN): bleibt INT_MIN, damit der Wächter
   jeder statischen Variable über _Init_thread_header geprüft wird */
    .section .tls$,"w"
    .balign 4
    .globl  _Init_thread_epoch
_Init_thread_epoch:
    .long   0x80000000
