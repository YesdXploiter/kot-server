// What our own copy of the game does differently. Each piece is placed at the address from `at` over the code of the original libthieves.so
// 2.85: assemble.py turns them into client.txt, and the patcher inserts that.

.macro at address
    .section .at.\address, "ax"
.endm

.macro is address, name                      // a name for a place in the game
    at \address
\name:
.endm

.macro page register, address                // register = address, a multiple of 0x1000
    .pushsection .at.\address, "ax"
page\@:
    .popsection
    adrp \register, page\@
.endm

.macro load register, address, offset        // register = what is at address + offset
    page \register, \address
    ldr \register, [\register, #\offset]
.endm

.macro method offset                         // method of object x0
    ldr x8, [x0]
    ldr x8, [x8, #\offset]
    blr x8
.endm

.set ADD, 0xc0                               // put another element inside
.set SHRINK, 0x250
.set PLACE, 0x290

// --- the game's own functions ---
is 0x13fa5c8, game                           // game state, the player in it at +0x18
is 0x13ebbb8, config                         // settings from the server
is 0x13f3328, shop_item                      // (settings, number) -> shop item
is 0x13b41b0, copy_item
is 0x13affb0, bought                         // the last purchase, its number at +0xc8
is 0x13df460, timer_left                     // how many seconds are left
is 0x13df054, timer_start
is 0x1f59c00, assign_string
is 0x1f5c2b0, to_number                      // (string, what to return if not a number)
is 0x1f5a190, to_text
is 0x1f59ca0, application
is 0x1f59780, new
is 0x1f597a0, delete
is 0x1f59fc0, create_image
is 0x1f5bf60, create_place
is 0x1f5b0f0, create_row
is 0x1f59d70, quad_size
is 0x1f5a1a0, text_new                       // text label: (position, string), then color and the rest
is 0x1f5a1c0, text_quad
is 0x1f5a1b0, text_color
is 0x1f5a3a0, text_big
is 0x1f5a1e0, text_build
is 0xfab87c, text_drop
is 0x164e094, watched                        // the video has been watched
is 0x164dd44, watched_end
is 0x15ae1d0, skin_page_end
is 0x15ee448, info_window                    // window (title, text, button)
is 0x14e61d8, hired_yet                      // the Architect is working
is 0x14e621c, hired_ahead                    // and is paid for more than one period ahead
is 0x14e62f4, hire_priced
is 0x14e6294, hire_go_on
is 0x14e6738, hired_tell
is 0x14e674c, hired_other
is 0x16e0b5c, page_add
is 0x1722f44, card_go_on
is 0x17558c8, loading                        // show or hide the "loading" window
is 0x1704080, card_bought

// The Architect in the settings: purchase number, price as text
.set ARCHITECT_ID,      0x1540
.set ARCHITECT_PRICE,   0x1570
// Shop item: number of the offer for orbs, price in orbs
.set OFFER,             0xa8
.set ORBS,              0x19c


// --- Bazaar --
// In the original, goods are given for watching an ad, but our own server has none, and even the button on the map is not visible.
at 0x176cecc                                 // the button on the map is there even without ads
    nop
at 0x176cedc
    nop
at 0x146f2c8                                 // the counter is open
    mov w0, #1
    ret
at 0x146f308                                 // and reminds about new goods
    mov w0, #1
at 0x164dd78                                 // "Claim": the video is ready
    mov w0, #1
at 0x164dd88                                 // and watched right away
    mov x0, x19
    mov w1, #1
    bl watched
    b watched_end


// --- dungeon skin ------
// It was also sold with an upgraded door for money; without the door, buying it for orbs crashes the game.
at 0x15ae17c                                 // there is no button with the door, nothing to hide
    b skin_page_end


// --- skin door -----
// When rebuilding your dungeon (without skulls, after the editor), the game copies the skin but forgets the door bought for it.
at 0x14afcc4                                    // x0 = current dungeon, x19 = new one, w8 = which fields it has
    ldr x9, [x0, #0x40]                         // the door and the skin lie next to each other
    orr w8, w8, #0x30
    str w8, [x19, #0x10]
    str x9, [x19, #0x40]

// --- contracts ---
at 0x1699c38                                 // a badge only with the number of rewards: the game always showed "!" there
    csel w2, w0, wzr, gt


// --- not enough orbs ---
at 0x15d706c                                 // the ordinary shop, not an empty list of orbs for money
    mov w4, wzr

at 0x173f78c                                 // and in the middle of a raid and at chests - "You don’t have enough orbs"
    stp x29, x30, [sp, #-32]!
    stp x20, x19, [sp, #16]
    mov x29, sp
.macro text address, offset                  // x0 = the game's string in its language
    bl application
    load x1, \address, \offset
    ldr x0, [x0, #0x20]
    method 0xa8
.endm
    text 0x219c000, 0xed8
    mov x19, x0
    text 0x219c000, 0xdb8
    mov x20, x0
    text 0x219c000, 0xd90
    mov x2, x0
    mov x0, x19
    mov x1, x20
    ldp x20, x19, [sp, #16]
    ldp x29, x30, [sp], #32
    b info_window


// --- Architect ----
// In the original he was sold for money. Now it is an ordinary purchase for orbs: the server sends the number and the price.
at 0x14e62bc                                 // the purchase price is a number from the text
    bl config
    mov w8, #ARCHITECT_PRICE
    add x0, x0, x8
    mov w1, wzr
    bl to_number
    str w0, [sp, #0x38 + ORBS]
    b hire_priced
at 0x14e6304                                 // and its number is that of the offer for orbs
    add x0, x20, #OFFER
at 0x14e6730                                 // bought
    b hired
at 0x14e6290                                 // the purchase has started
    b hire

at 0x16e0880                                 // the Architect page: orb icon and a number instead of two prices
    mov x19, x0
    load x8, 0x2137000, 0xb08
    ldr x0, [x8]
    mov x1, #-1
    mov w2, wzr
    mov w3, #1
    bl create_image
    mov x22, x0
    bl config
    mov w8, #ARCHITECT_PRICE
    add x0, x0, x8
    load x8, 0x2180000, 0x0f0
    ldr x1, [x8]
    bl price_row
    mov x1, x0
    mov x0, x22
    method ADD
    b page_add

at 0x1722bc4                                 // card in the shop: a button like on other goods
    bl config
    mov x20, x0
    mov w8, #ARCHITECT_ID
    add x1, x0, x8
    bl shop_item
    mov x1, x0
    add x0, x19, #0x4d0
    bl copy_item
    mov w8, #ARCHITECT_ID
    add x1, x20, x8
    add x0, x19, #0x4d0 + OFFER
    bl assign_string
    mov w8, #ARCHITECT_PRICE
    add x0, x20, x8
    mov w1, wzr
    bl to_number
    str w0, [x19, #0x4d0 + ORBS]
    load x8, 0x2136000, 0xf48
    ldr x21, [x8]
    mov x0, x21
    bl create_place
    mov x22, x0
    str x0, [x19, #0x9a0]
    load x8, 0x2146000, 0x430
    ldr x0, [x8]
    mov x1, x21
    mov w2, #1
    mov w3, wzr
    bl create_image
    mov x1, x0
    mov x0, x22
    method ADD
    mov w8, #ARCHITECT_PRICE
    add x0, x20, x8
    mov x1, x21
    bl price_row
    mov x1, x0
    mov x0, x22
    method ADD
    b card_go_on
at 0x1722ffc                                 // without the discount badge
    nop

at 0x1722d00                                 // the former card's place is free, the inserts live here

price_row:                                   // (price as string, position) -> orb icon and number
    stp x29, x30, [sp, #-0x100]!
    mov x29, sp
    stp x19, x20, [sp, #0x10]
    mov x19, x1
    bl to_text
    mov x1, x0
    add x0, sp, #0x30
    bl text_new
    add x0, sp, #0x30
    mov x1, x19
    bl text_quad
    bl text_big
    page x1, 0x8d5000
    add x1, x1, #0x8b8
    bl text_color
    bl text_build
    mov x20, x0
    add x0, sp, #0x30
    bl text_drop
    load x8, 0x2137000, 0x028
    ldr x0, [x8]
    load x8, 0x2136000, 0xe50
    ldr x1, [x8]
    mov w2, #1
    mov w3, #1
    bl create_image
    str x0, [sp, #0x20]
    mov w0, #16
    bl new
    ldr x8, [sp, #0x20]
    stp x8, x20, [x0]
    add x8, x0, #16
    stp x0, x8, [sp, #0xe8]
    str x8, [sp, #0xf8]
    add x0, sp, #0xe8
    fmov s0, #10.0
    mov w1, #16
    movi d1, #0
    movi d2, #0
    bl create_row
    mov x20, x0
    ldr x0, [sp, #0xe8]
    bl delete
    mov x0, x19
    bl quad_size
    ldr s1, [x20, #0x44]
    fcmp s1, s0
    b.le 1f
    fdiv s0, s1, s0                          // does not fit - squeeze it
    mov x0, x20
    method SHRINK
1:  mov x0, x20
    mov x1, x19
    method PLACE
    mov x0, x20
    ldp x19, x20, [sp, #0x10]
    ldp x29, x30, [sp], #0x100
    ret

hired:                                       // the game sets the period itself, and the screens update at once
    bl bought
    ldur w8, [x0, #0xc9]
    mov w9, #0x7261                          // "arch"
    movk w9, #0x6863, lsl #16
    cmp w8, w9
    b.eq 1f
    b hired_other
1: bl game
    ldr x20, [x0, #0x18]
    add x20, x20, #0x8a8
    mov x0, x20
    bl timer_left
    sub sp, sp, #0x50
    cmp w0, #0
    csel w8, w0, wzr, gt
    str w8, [sp, #0x40]
    bl config
    ldr x8, [x0, #0x1520]
    mov w9, #1000
    udiv x8, x8, x9
    ldr w9, [sp, #0x40]
    add w8, w8, w9
    str w8, [sp, #0x28]
    str xzr, [sp, #0x18]
    mov x8, #0x200000000000                  // 3600.0
    movk x8, #0x40ac, lsl #48
    str x8, [sp, #0x20]
    mov x0, x20
    mov x1, sp
    bl timer_start
    add sp, sp, #0x50
    b hired_tell

hire:                                        // no more than one period ahead is sold
    stp x29, x30, [sp, #-32]!
    str x0, [sp, #16]
    bl hired_yet
    tbz w0, #0, 1f
    ldr x0, [sp, #16]
    bl hired_ahead
    tbnz w0, #0, 1f
    ldp x29, x30, [sp], #32
    ret
1:  ldr x0, [sp, #16]
    ldp x29, x30, [sp], #32
    stp x29, x30, [sp, #-64]!
    b hire_go_on

card_price:                                  // x0 = where to put the offer number, x1 = number, x20 - card, x21 - shop item
    stp x29, x30, [sp, #-16]!
    bl assign_string
    add x0, x20, #0x58
    mov w1, wzr
    bl to_number
    str w0, [x21, #ORBS]
    ldp x29, x30, [sp], #16
    ret


// --- "Lock Breaker Cards"
// These too were sold only for money.
at 0x1702b20
    add x0, x21, #OFFER
at 0x1702b28
    bl card_price
at 0x1704060                                 // bought: the game asked for a fresh record only after a purchase with money
    mov w0, wzr
    bl loading
    mov x0, x19
    method 0x3b0
    b card_bought
