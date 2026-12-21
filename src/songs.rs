//! The songbook numbers are also the identifiers used by the crew protocol.
//! Game time is authoritative. A link never transfers songs or voice clips.
pub const FILES: [&str; 28] = [
    "heave.ogg",
    "home.ogg",
    "tavern.ogg",
    "thread.ogg",
    "gulls.ogg",
    "hammer.ogg",
    "embers.ogg",
    "glass.ogg",
    "hush.ogg",
    "whale.ogg",
    "return.ogg",
    "red.ogg",
    "count.ogg",
    "dawn.ogg",
    "start.ogg",
    "land.ogg",
    "sail.ogg",
    "gun.ogg",
    "loot.ogg",
    "port.ogg",
    "storm.ogg",
    "leak.ogg",
    "fire.ogg",
    "lost.ogg",
    "sunk.ogg",
    "mend.ogg",
    "full.ogg",
    "morn.ogg",
];

// Lyric entries and beat positions are milliseconds from the beginning of
// the distributed Ogg, after trimming. Empty pairs mark instrumental bars.
// The pulse follows tempo drift in the work songs and the slower lullaby.
pub struct Song {
    pub name: &'static str,
    pub maker: &'static str,
    pub category: &'static str,
    pub unlock: u32,
    beats: &'static [u16],
    words: &'static [(u16, &'static str, &'static str)],
}
pub static LIST: [Song; 14] = [
    Song {
        name: "Haul Her High",
        maker: "MiniMax-Music3",
        category: "巻き上げ唄",
        unlock: 0,
        beats: &[
            0, 618, 1236, 1854, 2472, 3090, 3708, 4326, 4944, 5562, 6180, 6798, 7416, 8034, 8652,
            9270, 9888, 10506, 11124, 11742, 12360, 12978, 13596, 14214, 14832, 15450, 16068,
            16718, 17264, 17868, 18485, 19064, 19621, 20213, 20782, 21362, 21927, 22512, 23046,
            23650, 24230, 24799, 25368, 25960, 26482, 27063, 27655, 28212, 28770, 29362, 29954,
            30525, 31097, 31668, 32240, 32811, 33383, 33954, 34525, 35097, 35668, 36240, 36811,
            37383, 37954, 38525, 39097, 39668, 40240,
        ],
        words: &[
            (
                0,
                "Whose is the light on the copper tide?",
                "あの銅色の潮に光るのは誰の灯だい",
            ),
            (
                4120,
                "Haul her high, haul her high!",
                "高く揚げろ　高く揚げろ",
            ),
            (8250, "Haul her up! Come on!", "帆を上げろ　さあ"),
            (
                10380,
                "Four little flames and a gale to ride",
                "小さな火を四つ　嵐に乗って",
            ),
            (
                15700,
                "Haul her high, lads, haul!",
                "さあ　もっと高く揚げろ",
            ),
            (18800, "Ho! Ho!", "ホー　ホー"),
            (
                20270,
                "One for the bow and two for the foam",
                "ひとつは船首に　ふたつは白波に",
            ),
            (
                24860,
                "Three for the ones who never came home",
                "みっつは帰らぬ仲間のために",
            ),
            (
                29470,
                "Four for the fire in the glass on the wall",
                "よっつは壁のランプのために",
            ),
            (
                33840,
                "Haul her high, lads, haul!",
                "さあ　もっと高く揚げろ",
            ),
            (38850, "", ""),
        ],
    },
    Song {
        name: "夕陽をすくう網",
        maker: "MiniMax-Music3",
        category: "舟歌",
        unlock: 0,
        beats: &[
            104, 829, 1554, 2279, 3003, 3728, 4453, 5178, 5903, 6628, 7352, 8077, 8802, 9527,
            10252, 10976, 11701, 12426, 13151, 13876, 14601, 15325, 16050, 16775, 17500, 18225,
            18949, 19674, 20399, 21124, 21849, 22574, 23298, 24023, 24748, 25473, 26198, 26923,
            27647, 28372, 29097, 29822, 30547, 31271, 31996, 32721, 33446, 34171, 34896, 35620,
            36345, 37070, 37795, 38520, 39244, 39969, 40694, 41419, 42144, 42869, 43593, 44318,
            45043, 45768, 46493, 47218,
        ],
        words: &[
            (
                6170,
                "よいさ　よいさ　帆を上げろ",
                "Heave, now heave and spread the sail",
            ),
            (
                11820,
                "夕陽をすくう　網はない",
                "No net can catch the setting sun",
            ),
            (17600, "それでも船を　出すわけは", "But still we put to sea"),
            (
                22720,
                "丘であの子が　待っている",
                "For one who waits upon the hill",
            ),
            (
                28820,
                "よいさ　よいさ　灯をともせ",
                "Heave and light the lantern",
            ),
            (34620, "よいさ　よいさ　帰ろうか", "Heave and turn for home"),
            (39520, "", ""),
        ],
    },
    Song {
        name: "A Share of the Moon",
        maker: "MiniMax-Music3",
        category: "酒場歌",
        unlock: 0,
        beats: &[
            162, 704, 1246, 1788, 2330, 2872, 3414, 3956, 4498, 5040, 5582, 6124, 6666, 7208, 7750,
            8292, 8834, 9376, 9918, 10460, 11002, 11544, 12086, 12620, 13154, 13688, 14222, 14768,
            15290, 15836, 16370, 16893, 17438, 17972, 18506, 19040, 19574, 20097, 20643, 21177,
            21711, 22245, 22779, 23313, 23859, 24393, 24915, 25461, 25995, 26529, 27051, 27585,
            28131, 28665, 29187, 29733, 30256, 30790, 31324, 31858, 32392, 32903, 33460, 33982,
            34516, 35062, 35596, 36107, 36653, 37198, 37732, 38266, 38801, 39358, 39857, 40380,
            40920, 41453, 41982, 42493, 43073, 43595, 44118, 44647, 45174, 45708, 46231, 46765,
            47311, 47833, 48366, 48900, 49433, 49967, 50500, 51034, 51567,
        ],
        words: &[
            (
                920,
                "I won a brass crown in a game of dice",
                "賽の勝負で真鍮の冠を手に入れた",
            ),
            (
                3290,
                "I paid for my supper and lost it twice!",
                "夕飯を払って　二度もすった",
            ),
            (
                5590,
                "Old Nan took my coat and my silver spoon",
                "上着と銀の匙を取られたから",
            ),
            (
                7650,
                "So I bought her a share of the rising moon!",
                "代わりに昇る月を半分買ってやった",
            ),
            (
                10890,
                "Roll that penny, spin that star!",
                "硬貨を転がせ　星を回せ",
            ),
            (
                13290,
                "Who's the richest rogue at the bar?",
                "ここで一番の金持ちは誰だい",
            ),
            (
                15280,
                "Empty my pockets and take my shoes",
                "懐を空にして　靴まで持ってけ",
            ),
            (
                17450,
                "I've got a song that I can't lose!",
                "俺の歌だけは　取られやしない",
            ),
            (19920, "", ""),
            (23500, "Ha!", "ハッ！"),
            (
                25000,
                "Oh, I woke at dawn on a barrel of tea",
                "夜が明けりゃ　茶の樽でお目覚め",
            ),
            (
                29230,
                "With half of the moon and a biscuit for me",
                "手には月の半分と　ビスケット",
            ),
            (
                33470,
                "I traded the moon for a key of brass",
                "月を真鍮の鍵に替え",
            ),
            (
                35650,
                "And opened the door to another glass!",
                "開けた扉の先には　もう一杯！",
            ),
            (
                38280,
                "Roll that penny, spin that star!",
                "硬貨を転がせ　星を回せ",
            ),
            (
                40430,
                "Who's the richest rogue at the bar?",
                "ここで一番の金持ちは誰だい",
            ),
            (
                42460,
                "Empty my pockets and take my shoes",
                "懐を空にして　靴まで持ってけ",
            ),
            (
                44680,
                "I've got a song that I can't lose!",
                "俺の歌だけは　取られやしない",
            ),
            (47110, "", ""),
            (49920, "Ha!", "ハッ！"),
        ],
    },
    Song {
        name: "宵火航路",
        maker: "MiniMax-Music3",
        category: "主題歌",
        unlock: 20,
        beats: &[
            442, 1232, 2021, 2811, 3600, 4390, 5179, 5969, 6758, 7548, 8337, 9092, 9846, 10694,
            11425, 12250, 13004, 13817, 14607, 15384, 16151, 16963, 17683, 18496, 19320, 20028,
            20791, 21549, 22304, 23117, 23860, 24684, 25462, 26217, 26983, 27761, 28504, 29316,
            30036, 30837, 31592, 32370, 33136, 33926, 34703, 35458, 36201, 36979, 37745, 38523,
            39301, 40044, 40787, 41588, 42308, 43086, 43817, 44583, 45350, 46109, 46869, 47628,
            48388, 49147, 49907, 50666, 51426,
        ],
        words: &[
            (
                12460,
                "名もなき島に　陽が沈む",
                "The sun goes down on a nameless isle",
            ),
            (
                18760,
                "なくした名前を　呼ぶように",
                "Calling out a long lost name",
            ),
            (
                24710,
                "遠くの鐘が　鳴るたびに",
                "Every time the far bells ring",
            ),
            (
                30620,
                "心の隅が　あたたかい",
                "A corner of my heart grows warm",
            ),
            (
                36510,
                "宵火　宵火　波を越え",
                "Little light, across the waves",
            ),
            (
                39480,
                "ちぎれた空を　縫い合わせ",
                "Stitch together a tattered sky",
            ),
            (
                42540,
                "宵火　宵火　船を漕げ",
                "Little light, pull at the oars",
            ),
            (
                45600,
                "君の明日へ　灯を運べ",
                "Bear this fire into your dawn",
            ),
            (49940, "", ""),
        ],
    },
    Song {
        name: "Three Gulls",
        maker: "MiniMax-Music3",
        category: "舟歌",
        unlock: 2,
        beats: &[
            400, 883, 1366, 1849, 2332, 2815, 3297, 3780, 4263, 4746, 5229, 5712, 6195, 6678, 7161,
            7644, 8127, 8609, 9092, 9575, 10058, 10541, 11024, 11507, 11990, 12473, 12956, 13439,
            13921, 14404, 14887, 15370, 15853, 16336, 16819, 17302, 17785, 18268, 18751, 19233,
            19716, 20199, 20682, 21165, 21648, 22131, 22614, 23097, 23580, 24063, 24545, 25028,
            25511, 25994, 26477, 26960, 27443, 27926, 28409, 28892, 29375, 29857, 30340, 30823,
            31306, 31789, 32272, 32755, 33238, 33721, 34204, 34687, 35169, 35652, 36135, 36618,
            37101, 37584, 38067, 38550, 39033, 39516, 39999, 40481, 40964, 41447, 41930, 42413,
            42896, 43379, 43862, 44345, 44828, 45311, 45793, 46276, 46759, 47242, 47725, 48208,
            48691, 49174, 49657, 50140, 50623, 51105, 51588, 52071, 52554, 53037, 53520, 54003,
            54486, 54969, 55452, 55935, 56417, 56900, 57383,
        ],
        words: &[
            (
                7930,
                "Three gulls flew where the compass broke",
                "羅針盤が壊れた所を　三羽のかもめが飛んだ",
            ),
            (
                11830,
                "One was silver, one was smoke",
                "一羽は銀色　一羽は煙",
            ),
            (
                15690,
                "One wore a bell on a crimson thread",
                "もう一羽は紅い糸に鈴をつけ",
            ),
            (
                19540,
                "She rang it twice and west we sped!",
                "二度鳴らすと　船は西へ飛んだ",
            ),
            (
                23430,
                "Ring us west on a sea of gold",
                "黄金の海を　西へと鳴らせ",
            ),
            (
                27340,
                "Ring us home before we're old!",
                "年を取る前に　家へ返しておくれ",
            ),
            (31270, "", ""),
            (
                32000,
                "When we were lost in a mile of grey",
                "一面の灰色に　迷ったときも",
            ),
            (
                35820,
                "A tiny bell taught night from day",
                "小さな鈴が　昼と夜を教えてくれた",
            ),
            (
                39680,
                "No chart of stars, no needle of steel",
                "星の海図も　鋼の針もない",
            ),
            (
                43600,
                "We let a bird command the wheel",
                "一羽の鳥に　舵を託した",
            ),
            (
                48550,
                "Ring us west on a sea of gold",
                "黄金の海を　西へと鳴らせ",
            ),
            (
                52530,
                "Ring us home before we're old!",
                "年を取る前に　家へ返しておくれ",
            ),
            (56140, "", ""),
        ],
    },
    Song {
        name: "三の釘",
        maker: "MiniMax-Music3",
        category: "船大工の唄",
        unlock: 4,
        beats: &[
            192, 1115, 2037, 2960, 3883, 4806, 5728, 6651, 7574, 8496, 9419, 10342, 11265, 12187,
            13110, 14033, 14956, 15878, 16801, 17724, 18646, 19569, 20492, 21415, 22337, 23260,
            24183, 25105, 26028, 26951, 27874, 28796, 29719, 30642, 31565, 32487, 33410, 34333,
            35255, 36178, 37101, 38024, 38946, 39869, 40792, 41714, 42637, 43560, 44483, 45405,
            46328, 47251, 48174, 49096, 50019, 50942,
        ],
        words: &[
            (280, "一の釘　どんとこい", "First nail, strike it true"),
            (4710, "二の釘　どんとこい", "Second nail, strike it through"),
            (7480, "三の釘で　穴ふさげ", "Third nail, plug the leak"),
            (
                11270,
                "親父の拳が　飛んでくる",
                "Here comes the old man's fist",
            ),
            (
                14850,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (
                18590,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (22170, "", ""),
            (26220, "一の板　どんとこい", "First plank, drive it home"),
            (
                30550,
                "二の板　どんとこい",
                "Second plank, keep out the foam",
            ),
            (33330, "三の板で　水止めろ", "Third plank, stop the sea"),
            (
                37020,
                "魚がおへそを　くすぐるぞ",
                "Or a fish will tickle your belly",
            ),
            (
                40780,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (
                44460,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (48140, "", ""),
        ],
    },
    Song {
        name: "酒のかわりに星を",
        maker: "MiniMax-Music3",
        category: "酒場歌",
        unlock: 3,
        beats: &[
            562, 1341, 2121, 2900, 3679, 4458, 5237, 6017, 6796, 7575, 8354, 9134, 9913, 10692,
            11448, 12209, 12976, 13684, 14473, 15228, 15983, 16749, 17504, 18270, 19024, 19779,
            20522, 21300, 22066, 22857, 23703, 24383, 25155, 25898, 26629, 27430, 28208, 28966,
            29732, 30487, 31253, 31985, 32774, 33494, 34307, 35046, 35801, 36544, 37275, 38042,
            38773, 39539, 40306, 41065, 41825, 42584, 43344, 44103, 44863,
        ],
        words: &[
            (
                800,
                "酒のかわりに　星をくれ",
                "Give me a star instead of wine",
            ),
            (
                7210,
                "星のかわりに　歌をやる",
                "And for that star I'll sing to you",
            ),
            (
                13680,
                "手拍子ふたつ　そらみっつ",
                "Clap twice, now once again",
            ),
            (
                16920,
                "明日の風は　俺のもの",
                "Tomorrow's wind belongs to me",
            ),
            (20750, "ああ　いい夜だ", "What a night"),
            (
                25870,
                "金のかわりに　夢をくれ",
                "Give me a dream instead of gold",
            ),
            (
                31830,
                "夢のかわりに　船をやる",
                "And for that dream I'll give a ship",
            ),
            (
                38030,
                "手拍子ふたつ　そらみっつ",
                "Clap twice, now once again",
            ),
            (
                40990,
                "明日の海は　俺のもの",
                "Tomorrow's sea belongs to me",
            ),
        ],
    },
    Song {
        name: "Roll the Glass",
        maker: "MiniMax-Music3",
        category: "酒場歌",
        unlock: 8,
        beats: &[
            147, 853, 1558, 2264, 2970, 3676, 4382, 5088, 5794, 6500, 7206, 7911, 8617, 9323,
            10029, 10735, 11441, 12147, 12853, 13558, 14264, 14970, 15676, 16382, 17067, 17752,
            18437, 19110, 19807, 20492, 21177, 21862, 22547, 23220, 23905, 24590, 25275, 25948,
            26633, 27318, 28003, 28688, 29362, 30035, 30720, 31393, 32078, 32763, 33437, 34122,
            34795, 35468, 36150, 36832, 37513, 38195, 38877, 39559, 40241, 40923,
        ],
        words: &[
            (
                0,
                "Roll the glass to the end of the table",
                "卓の端までグラスを転がせ",
            ),
            (
                2730,
                "Let it sail to the end of the world",
                "そのまま世界の果てまで行け",
            ),
            (
                5510,
                "Let it find us a captain who's able",
                "碇を上げて踊れるような",
            ),
            (
                8240,
                "To dance while the anchors are furled!",
                "そんな船長を探してくれ",
            ),
            (
                10970,
                "Swing to port, fall to starboard!",
                "左へ揺れて右へ倒れろ",
            ),
            (
                13690,
                "Drink to a deck that won't roll!",
                "揺れない甲板に乾杯だ",
            ),
            (18320, "", ""),
            (
                19100,
                "Pass a cup to the lass by the chimney",
                "暖炉の娘に　杯を回せ",
            ),
            (
                21760,
                "Pass the hat to the man by the door",
                "戸口の男に　帽子を回せ",
            ),
            (
                24390,
                "He's been trying to pay for his dinner",
                "あいつは晩飯の代金を",
            ),
            (
                27030,
                "With a coin that he drew on the floor!",
                "床に描いた硬貨で払うつもりだ",
            ),
            (
                29830,
                "Swing to port, fall to starboard!",
                "左へ揺れて右へ倒れろ",
            ),
            (
                32510,
                "Drink to a deck that won't roll!",
                "揺れない甲板に乾杯だ",
            ),
            (37220, "", ""),
            (38750, "Oh, oh!", "オー　オー！"),
        ],
    },
    Song {
        name: "貝殻の子守唄",
        maker: "MiniMax-Music3",
        category: "凪の唄",
        unlock: 10,
        beats: &[
            367, 1152, 1936, 2720, 3505, 4289, 5073, 5857, 6642, 7426, 8210, 8995, 9779, 10563,
            11348, 12132, 12910, 13700, 14489, 15256, 16033, 16800, 17578, 18355, 19133, 19911,
            20701, 21467, 22210, 22999, 23766, 24520, 25298, 26076, 26854, 27620, 28398, 29176,
            29931, 30708, 31498, 32264, 33030, 33797, 34575, 35341, 36119, 36873, 37628, 38406,
            39184, 39962, 40716, 41494, 42260, 43027, 43804, 44559, 45302, 46080, 46835, 47601,
            48367, 49122, 49888, 50652, 51417, 52181, 52945, 53710, 54474,
        ],
        words: &[
            (7190, "眠れ　小さな　貝殻よ", "Sleep, little shell"),
            (11220, "波の枕に　身をまかせ", "On a pillow of waves"),
            (
                14250,
                "夢で　あの子の　耳にゆけ",
                "Visit a child's ear in a dream",
            ),
            (18850, "ゆらり揺られて　海の上", "Gently rocking on the sea"),
            (23540, "ゆらり揺られて　夢の中", "Gently rocking in a dream"),
            (27080, "", ""),
            (31370, "眠れ　小さな　貝殻よ", "Sleep, little shell"),
            (
                34640,
                "星の道しるべ　たどりつつ",
                "Follow the signs among the stars",
            ),
            (
                37630,
                "明日はあの子の　手のひらへ",
                "Tomorrow in the palm of a child",
            ),
            (42310, "ゆらり揺られて　海の上", "Gently rocking on the sea"),
            (46750, "ゆらり揺られて　夢の中", "Gently rocking in a dream"),
            (50300, "", ""),
        ],
    },
    Song {
        name: "鯨の笛",
        maker: "MiniMax-Music3",
        category: "舟歌",
        unlock: 13,
        beats: &[
            124, 924, 1724, 2524, 3324, 4124, 4924, 5724, 6524, 7324, 8124, 8924, 9724, 10524,
            11324, 12124, 12924, 13724, 14524, 15324, 16124, 16924, 17724, 18524, 19325, 20125,
            20925, 21725, 22525, 23325, 24125, 24925, 25725, 26525, 27325, 28125, 28925, 29725,
            30525, 31325, 32125, 32925, 33725, 34525, 35325, 36125, 36925, 37725, 38525, 39325,
            40125, 40925, 41725, 42525, 43325, 44125, 44925, 45725, 46525, 47325, 48125, 48925,
            49725, 50525, 51325, 52125, 52925, 53725, 54525,
        ],
        words: &[
            (0, "鯨の骨で　笛を吹く", "I play a flute of whalebone"),
            (3220, "", ""),
            (
                6440,
                "遠いみなとで　鐘が鳴る",
                "A bell rings in a distant port",
            ),
            (9660, "", ""),
            (
                12830,
                "空の魚も　歌う夜",
                "Even the fish in the sky sing tonight",
            ),
            (19200, "船の行く手に　花が咲く", "Flowers open in our wake"),
            (23900, "", ""),
            (
                25690,
                "水面の月に　穴ひとつ",
                "One hole in the moon on the water",
            ),
            (
                28870,
                "そこから吹いた　風の色",
                "And the colour of the wind blowing through",
            ),
            (
                32060,
                "空の魚も　歌う夜",
                "Even the fish in the sky sing tonight",
            ),
            (35310, "船の行く手に　花が咲く", "Flowers open in our wake"),
            (38550, "", ""),
            (41660, "鯨の骨で　笛を吹く", "I play a flute of whalebone"),
            (44650, "", ""),
            (
                48100,
                "遠いみなとで　鐘が鳴る",
                "A bell rings in a distant port",
            ),
            (51150, "", ""),
        ],
    },
    Song {
        name: "ただいま　みなとの灯",
        maker: "MiniMax-Music3",
        category: "帰港歌",
        unlock: 1,
        beats: &[
            244, 771, 1297, 1824, 2351, 2877, 3404, 3931, 4458, 4984, 5511, 6038, 6564, 7091, 7618,
            8144, 8671, 9198, 9724, 10251, 10778, 11304, 11831, 12358, 12885, 13411, 13938, 14465,
            14991, 15518, 16045, 16571, 17098, 17625, 18151, 18678, 19205, 19732, 20258, 20785,
            21312, 21838, 22365, 22892, 23418, 23945, 24472, 24998, 25525, 26052, 26579, 27105,
            27632, 28159, 28685, 29212, 29739, 30265, 30792, 31319, 31845, 32372, 32899, 33425,
            33952, 34479, 35006, 35532, 36059, 36586, 37112, 37639, 38166, 38692, 39219, 39746,
            40272, 40799, 41326, 41853, 42379, 42906, 43433, 43959, 44486, 45013, 45539, 46066,
            46593, 47119, 47646, 48173, 48699, 49226, 49753, 50280, 50806, 51333, 51860, 52386,
            52913, 53440, 53966, 54493, 55020, 55546, 56073, 56600, 57127, 57653, 58180, 58707,
            59233, 59760,
        ],
        words: &[
            (0, "ただいま　ただいま", "Home at last, we're home"),
            (4120, "", ""),
            (
                12730,
                "ただいま　ただいま　みなとの灯",
                "Home at last, sweet harbor light",
            ),
            (
                16870,
                "小さなあかりを　連れてきた",
                "I brought a little flame with me",
            ),
            (
                21100,
                "ただいま　ただいま　丘の上",
                "Home at last, upon the hill",
            ),
            (
                25250,
                "まだあたたかい　パンの匂い",
                "The smell of bread still warm",
            ),
            (32110, "", ""),
            (
                36010,
                "みなとの坂を　駆け上がれ",
                "Run up the hill above the bay",
            ),
            (
                40250,
                "灯台守の　お出迎え",
                "The keeper waits to welcome us",
            ),
            (44360, "おお", "Oh!"),
            (
                47870,
                "ただいま　ただいま　みなとの灯",
                "Home at last, sweet harbor light",
            ),
            (
                51950,
                "また明日ねと　帆が揺れる",
                "The sail waves, see you tomorrow",
            ),
            (56580, "", ""),
        ],
    },
    Song {
        name: "Red Is the Rope",
        maker: "MiniMax-Music3",
        category: "嵐の舟歌",
        unlock: 16,
        beats: &[
            21, 513, 1005, 1497, 1989, 2480, 2972, 3464, 3956, 4448, 4939, 5431, 5923, 6415, 6907,
            7398, 7890, 8382, 8905, 9392, 9892, 10379, 10879, 11343, 11854, 12353, 12829, 13340,
            13816, 14303, 14791, 15267, 15743, 16219, 16707, 17206, 17690, 18158, 18622, 19168,
            19644, 20109, 20584, 21119, 21595, 22047, 22535, 23069, 23452, 23928, 24416, 24880,
            25368, 25842, 26297, 26819, 27283, 27725, 28212, 28700, 29141, 29687, 30128, 30650,
            31138, 31579, 32067, 32508, 33065, 33541, 34040, 34485, 34888, 35447, 35933, 36453,
            36897, 37361, 37837, 38359, 38812, 39230, 39741, 40101, 40705, 41123, 41599, 42040,
            42516, 42980, 43421, 43909, 44362, 44838, 45279, 45801, 46254, 46742, 47171, 47671,
            48140, 48609, 49077, 49546, 50015, 50484,
        ],
        words: &[
            (1100, "Oh!", "オー！"),
            (
                3210,
                "Red is the rope and black is the rain",
                "綱は赤く　雨は黒い",
            ),
            (
                6660,
                "Iron in the sky, salt in the vein",
                "空には鉄　血には潮",
            ),
            (
                10690,
                "Strike the topsail, lash the wheel",
                "上帆を畳め　舵を縛れ",
            ),
            (14780, "Bring the thunder down to heel!", "雷さえも従わせろ"),
            (
                17630,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                20350,
                "Storm takes silver, the ship is mine!",
                "銀は嵐にくれてやる　船は俺のものだ",
            ),
            (
                23960,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                26710,
                "Storm takes silver, the ship is mine!",
                "銀は嵐にくれてやる　船は俺のものだ",
            ),
            (
                30460,
                "Wind off the bow, a wall to climb",
                "船首の風は　越えるべき壁",
            ),
            (
                33640,
                "A hammer on the mast, keeping time",
                "マストを槌で叩き　拍を刻め",
            ),
            (
                37630,
                "Pay no toll to the blood-red sea",
                "血の色の海に　銭など払うな",
            ),
            (
                41630,
                "Hell can wait for the likes of me",
                "地獄にゃしばらく　待ってもらう",
            ),
            (
                43970,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                46810,
                "Storm takes silver, the ship is mine!",
                "銀は嵐にくれてやる　船は俺のものだ",
            ),
        ],
    },
    Song {
        name: "五更かぞえ唄",
        maker: "ACE Music",
        category: "数え唄",
        unlock: 6,
        beats: &[
            251, 870, 1509, 2140, 2746, 3372, 4019, 4630, 5243, 5870, 6500, 7135, 7742, 8362, 8985,
            9612, 10235, 10858, 11485, 12110, 12735, 13360, 13987, 14608, 15237, 15860, 16485,
            17110, 17735, 18362, 18985, 19610, 20238, 20865, 21490, 22115, 22742, 23365, 23990,
            24615, 25242, 25863, 26488, 27115, 27740, 28363, 28992, 29609, 30250, 30874, 31493,
            32138, 32745, 33387, 33995, 34635, 35243, 35870, 36495, 37123, 37740, 38365, 38994,
            39615, 40240, 40865, 41494, 42113, 42740, 43361, 43990, 44611, 45240, 45860, 46490,
            47112, 47738, 48356, 48987, 49610, 50237, 50858, 51485, 52110, 52735, 53358, 53985,
            54610,
        ],
        words: &[
            (
                100,
                "初更ひとつ　灯をともせ",
                "First watch, one, light the lamp",
            ),
            (2690, "ホーイ　灯をともせ", "Ho, light the lamp!"),
            (
                5100,
                "二更ふたつ　綱を巻け",
                "Second watch, two, haul the line",
            ),
            (7700, "ホーイ　綱を巻け", "Ho, haul the line!"),
            (
                10110,
                "三更みっつ　霧を裂け",
                "Third watch, three, cut through the fog",
            ),
            (12680, "ホーイ　霧を裂け", "Ho, cut through the fog!"),
            (
                15110,
                "四更よっつ　影を撒け",
                "Fourth watch, four, lose the shadows",
            ),
            (17670, "ホーイ　影を撒け", "Ho, lose the shadows!"),
            (
                20100,
                "五更いつつで　夜が明ける",
                "Fifth watch, five, the day will break",
            ),
            (
                25100,
                "二十の灯を　連れて帰る",
                "We carry twenty lanterns home",
            ),
            (
                30100,
                "波は高いが　舵は軽い",
                "High rolls the sea, light turns the helm",
            ),
            (32660, "ホーイ　舵は軽い", "Ho, light turns the helm!"),
            (
                35110,
                "追手は来るが　灯は消えぬ",
                "They give chase, but our light holds fast",
            ),
            (37660, "ホーイ　灯は消えぬ", "Ho, our light holds fast!"),
            (
                40090,
                "五更いつつで　夜が明ける",
                "Fifth watch, five, the day will break",
            ),
            (
                45110,
                "二十の灯を　連れて帰る",
                "We carry twenty lanterns home",
            ),
            (49960, "", ""),
        ],
    },
    Song {
        name: "暁の引き潮",
        maker: "ACE Music",
        category: "器楽",
        unlock: 0,
        beats: &[
            141, 850, 1571, 2290, 3002, 3702, 4430, 5145, 5869, 6576, 7286, 8004, 8704, 9412,
            10141, 10855, 11568, 12286, 12999, 13712, 14426, 15146, 15855, 16572, 17282, 18004,
            18711, 19433, 20142, 20863, 21571, 22289, 23000, 23717, 24429, 25142, 25856, 26571,
            27286, 28002, 28715, 29432, 30144, 30860, 31572, 32286, 33000, 33716, 34427, 35141,
            35856, 36573, 37284, 38000, 38715, 39429, 40147, 40856, 41571, 42283, 42997, 43713,
            44427, 45139, 45854, 46570, 47283, 47953, 48711, 49425,
        ],
        words: &[(0, "", "")],
    },
];

pub const LENGTH: [f32; 14] = [
    39.88, 47.15, 51.35, 51.18, 57.08, 50.45, 44.53, 40.58, 53.95, 53.86, 59.62, 50.29, 54.74,
    50.02,
];
pub fn line(id: usize, sec: f32) -> (&'static str, &'static str) {
    let words = LIST[id].words;
    let idx = words.partition_point(|v| f32::from(v.0) <= sec * 1000.);
    if idx == 0 || sec >= LENGTH[id] {
        return ("", "");
    }
    let (_, a, b) = words[idx - 1];
    (a, b)
}

/// The visual pendulum, tap judgement, and crew resync use the same clock.
pub fn pulse(id: usize, seconds: f32) -> (f32, f32) {
    let beats = LIST[id].beats;
    let ms = seconds * 1000.;
    let j = beats
        .partition_point(|&v| f32::from(v) <= ms)
        .clamp(1, beats.len() - 1);
    let a = f32::from(beats[j - 1]);
    let dt = f32::from(beats[j]) - a;
    let unit = (j - 1) as f32 + (ms - a) / dt;
    (unit, (unit.round() - unit).abs() * dt * 0.001)
}

pub const CALLS: [&str; 14] = [
    "出航だ　北に明かりが見えるぞ",
    "前方、岩礁！　舵を切って",
    "帆を上げろ！",
    "敵が来るぞ！",
    "明かりをひとつ、もらったよ",
    "おかえり　今夜はおごるよ",
    "嵐が来るぞ　帆を畳め！",
    "船底に穴が開いた　修理を急げ！",
    "一斉に、撃て！",
    "また、あの灯台へ帰ろう",
    "沈めたぞ！　寄せろ、灯をもらう",
    "穴は塞いだ　まだ走れる",
    "満載だ　灯台へ舵を取れ",
    "夜が明けるぞ　二十の灯、みな届いた",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_cue_fits_its_recording() {
        for (i, song) in LIST.iter().enumerate() {
            assert!(song.unlock <= 20);
            assert!(song.beats.len() > 32);
            assert!(song.words.windows(2).all(|p| p[1].0 > p[0].0));
            assert!(
                song.words
                    .iter()
                    .all(|v| f32::from(v.0) < LENGTH[i] * 1000.)
            );
            assert_eq!(line(i, LENGTH[i]), ("", ""));
            for pair in song.beats.windows(2) {
                assert!((300..=980).contains(&(pair[1] - pair[0])));
                let time = f32::from(pair[0]) / 1000.;
                assert!(pulse(i, time).1 < 0.0001);
                let midway = time + f32::from(pair[1] - pair[0]) / 2000.;
                assert!(pulse(i, midway).1 > 0.140);
            }
        }
    }
}
