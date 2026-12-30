/*
 * Copyright (C) 2021, 2024 nukeykt
 *
 *  Redistribution and use of this code or any derivative works are permitted
 *  provided that the following conditions are met:
 *
 *   - Redistributions may not be sold, nor may they be used in a commercial
 *     product or activity.
 *
 *   - Redistributions that are modified from the original source must include
 * the complete source code, including the source code for all components used
 * by a binary built from the modified sources. However, as a special exception,
 * the source code distributed need not include anything that is normally
 * distributed (in either source or binary form) with the major components
 * (compiler, kernel, and so on) of the operating system on which the executable
 * runs, unless that component itself accompanies the executable.
 *
 *   - Redistributions must reproduce the above copyright notice, this list of
 *     conditions and the following disclaimer in the documentation and/or other
 *     materials provided with the distribution.
 *
 *  THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
 *  AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 *  IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 *  ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 *  LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 *  CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 *  SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 *  INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 *  CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 *  ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *  POSSIBILITY OF SUCH DAMAGE.
 */
// PCM implementation also includes the 2026 refactoring by Gene J.B. (Sterr1).
// Initial translation from the local C++ core; see tools/port_core.py.
pub const interp_lut: [[i32; 128]; 3] = [
    [
        3385i32, 3401i32, 3417i32, 3432i32, 3448i32, 3463i32, 3478i32, 3492i32, 3506i32, 3521i32,
        3534i32, 3548i32, 3562i32, 3575i32, 3588i32, 3601i32, 3614i32, 3626i32, 3638i32, 3650i32,
        3662i32, 3673i32, 3685i32, 3696i32, 3707i32, 3718i32, 3728i32, 3739i32, 3749i32, 3759i32,
        3768i32, 3778i32, 3787i32, 3796i32, 3805i32, 3814i32, 3823i32, 3831i32, 3839i32, 3847i32,
        3855i32, 3863i32, 3870i32, 3878i32, 3885i32, 3892i32, 3899i32, 3905i32, 3912i32, 3918i32,
        3924i32, 3930i32, 3936i32, 3942i32, 3948i32, 3953i32, 3958i32, 3963i32, 3968i32, 3973i32,
        3978i32, 3983i32, 3987i32, 3991i32, 3995i32, 4000i32, 4004i32, 4007i32, 4011i32, 4015i32,
        4018i32, 4022i32, 4025i32, 4028i32, 4031i32, 4034i32, 4037i32, 4040i32, 4042i32, 4045i32,
        4047i32, 4050i32, 4052i32, 4054i32, 4057i32, 4059i32, 4061i32, 4063i32, 4064i32, 4066i32,
        4068i32, 4070i32, 4071i32, 4073i32, 4074i32, 4076i32, 4077i32, 4078i32, 4079i32, 4081i32,
        4082i32, 4083i32, 4084i32, 4085i32, 4086i32, 4086i32, 4087i32, 4088i32, 4089i32, 4089i32,
        4090i32, 4091i32, 4091i32, 4092i32, 4092i32, 4093i32, 4093i32, 4094i32, 4094i32, 4094i32,
        4094i32, 4095i32, 4095i32, 4095i32, 4095i32, 4095i32, 4095i32, 4095i32,
    ],
    [
        710i32, 726i32, 742i32, 758i32, 775i32, 792i32, 809i32, 826i32, 844i32, 861i32, 879i32,
        897i32, 915i32, 933i32, 952i32, 971i32, 990i32, 1009i32, 1028i32, 1047i32, 1067i32,
        1087i32, 1106i32, 1126i32, 1147i32, 1167i32, 1188i32, 1208i32, 1229i32, 1250i32, 1271i32,
        1292i32, 1314i32, 1335i32, 1357i32, 1379i32, 1400i32, 1423i32, 1445i32, 1467i32, 1489i32,
        1512i32, 1534i32, 1557i32, 1580i32, 1602i32, 1625i32, 1648i32, 1671i32, 1695i32, 1718i32,
        1741i32, 1764i32, 1788i32, 1811i32, 1835i32, 1858i32, 1882i32, 1906i32, 1929i32, 1953i32,
        1977i32, 2000i32, 2024i32, 2048i32, 2069i32, 2095i32, 2119i32, 2143i32, 2166i32, 2190i32,
        2214i32, 2237i32, 2261i32, 2284i32, 2308i32, 2331i32, 2355i32, 2378i32, 2401i32, 2425i32,
        2448i32, 2471i32, 2494i32, 2517i32, 2539i32, 2562i32, 2585i32, 2607i32, 2630i32, 2652i32,
        2674i32, 2696i32, 2718i32, 2740i32, 2762i32, 2783i32, 2805i32, 2826i32, 2847i32, 2868i32,
        2889i32, 2910i32, 2931i32, 2951i32, 2971i32, 2991i32, 3011i32, 3031i32, 3051i32, 3070i32,
        3089i32, 3108i32, 3127i32, 3146i32, 3164i32, 3182i32, 3200i32, 3218i32, 3236i32, 3253i32,
        3271i32, 3288i32, 3304i32, 3321i32, 3338i32, 3354i32, 3370i32,
    ],
    [
        0i32, 0i32, 0i32, 1i32, 1i32, 1i32, 2i32, 2i32, 3i32, 3i32, 3i32, 4i32, 4i32, 5i32, 5i32,
        6i32, 6i32, 7i32, 8i32, 8i32, 9i32, 10i32, 10i32, 11i32, 12i32, 13i32, 14i32, 15i32, 16i32,
        17i32, 18i32, 19i32, 20i32, 22i32, 23i32, 24i32, 26i32, 27i32, 29i32, 30i32, 32i32, 34i32,
        36i32, 38i32, 40i32, 42i32, 44i32, 46i32, 49i32, 51i32, 53i32, 56i32, 59i32, 62i32, 65i32,
        68i32, 71i32, 74i32, 77i32, 81i32, 84i32, 88i32, 92i32, 96i32, 100i32, 104i32, 109i32,
        113i32, 118i32, 122i32, 127i32, 132i32, 137i32, 143i32, 148i32, 154i32, 160i32, 165i32,
        171i32, 178i32, 184i32, 191i32, 197i32, 204i32, 211i32, 219i32, 226i32, 234i32, 241i32,
        249i32, 257i32, 266i32, 274i32, 283i32, 292i32, 301i32, 310i32, 319i32, 329i32, 339i32,
        349i32, 359i32, 369i32, 380i32, 391i32, 402i32, 413i32, 424i32, 436i32, 448i32, 460i32,
        472i32, 484i32, 497i32, 510i32, 523i32, 536i32, 549i32, 563i32, 577i32, 591i32, 605i32,
        619i32, 634i32, 648i32, 663i32, 679i32, 694i32,
    ],
];
pub const flip_nibble_lut: [u8; 16] = [
    (0i32 as u8),
    (8i32 as u8),
    (4i32 as u8),
    (12i32 as u8),
    (2i32 as u8),
    (10i32 as u8),
    (6i32 as u8),
    (14i32 as u8),
    (1i32 as u8),
    (9i32 as u8),
    (5i32 as u8),
    (13i32 as u8),
    (3i32 as u8),
    (11i32 as u8),
    (7i32 as u8),
    (15i32 as u8),
];
pub const tvc_lut: [u8; 4] = [(3i32 as u8), (15i32 as u8), (63i32 as u8), (127i32 as u8)];
