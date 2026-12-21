//! The songbook numbers are also the identifiers used by the crew protocol.
//! Game time is authoritative. A link never transfers songs or voice clips.
pub const FILES: [&str; 29] = [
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
    "capstan.ogg",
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
pub static LIST: [Song; 15] = [
    Song {
        name: "Haul Her High",
        maker: "ACE Music",
        category: "巻き上げ唄",
        unlock: 0,
        beats: &[
            20, 728, 1434, 2141, 2847, 3564, 4274, 4981, 5689, 6399, 7102, 7801, 8521, 9225, 9923,
            10680, 11391, 12103, 12814, 13526, 14226, 14949, 15661, 16372, 17084, 17795, 18507,
            19225, 19930, 20643, 21358, 22063, 22770, 23478, 24170, 24877, 25580, 26295, 27002,
            27721, 28453, 29165, 29910, 30640, 31333, 32045, 32756, 33474, 34177, 34880, 35609,
            36304, 37009, 37718, 38418, 39111,
        ],
        words: &[
            (
                5130,
                "Whose is the light on the copper tide?",
                "あの銅色の潮に光るのは誰の灯だい",
            ),
            (
                8030,
                "Haul her high, haul her high!",
                "高く揚げろ　高く揚げろ",
            ),
            (10770, "Haul her up! Come on!", "帆を上げろ　さあ"),
            (
                13230,
                "Four little flames and a gale to ride",
                "小さな火を四つ　嵐に乗って",
            ),
            (
                16110,
                "Haul her high, lads, haul!",
                "さあ　もっと高く揚げろ",
            ),
            (19130, "Ho! Ho!", "ホー　ホー"),
            (
                21670,
                "One for the bow and two for the foam",
                "ひとつは船首に　ふたつは白波に",
            ),
            (
                24510,
                "Three for the ones who never came home",
                "みっつは帰らぬ仲間のために",
            ),
            (
                27390,
                "Four for the fire in the glass on the wall",
                "よっつは壁のランプのために",
            ),
            (
                30110,
                "Haul her high, lads, haul!",
                "さあ　もっと高く揚げろ",
            ),
            (33350, "", ""),
        ],
    },
    Song {
        name: "夕陽をすくう網",
        maker: "ACE Music",
        category: "舟歌",
        unlock: 0,
        beats: &[
            20, 813, 1609, 2394, 3183, 3964, 4753, 5539, 6328, 7124, 7940, 8735, 9543, 10343,
            11129, 11922, 12720, 13516, 14297, 15099, 15900, 16690, 17481, 18269, 19068, 19868,
            20659, 21449, 22246, 23041, 23840, 24634, 25447, 26238, 27041, 27818, 28625, 29394,
            30190, 30956, 31747, 32527, 33321, 34098, 34895, 35674, 36469, 37257, 38049, 38837,
            39636, 40415, 41211, 41996, 42800, 43588, 44390, 45178, 45974,
        ],
        words: &[
            (
                6144,
                "よいさ　よいさ　帆を上げろ",
                "Heave, now heave and spread the sail",
            ),
            (
                12344,
                "夕陽をすくう　網はない",
                "No net can catch the setting sun",
            ),
            (17924, "それでも船を　出すわけは", "But still we put to sea"),
            (
                24844,
                "丘であの子が　待っている",
                "For one who waits upon the hill",
            ),
            (
                29744,
                "よいさ　よいさ　灯をともせ",
                "Heave and light the lantern",
            ),
            (37804, "よいさ　よいさ　帰ろうか", "Heave and turn for home"),
            (43514, "", ""),
        ],
    },
    Song {
        name: "A Share of the Moon",
        maker: "ACE Music",
        category: "酒場歌",
        unlock: 0,
        beats: &[
            20, 402, 833, 1236, 1644, 2051, 2463, 2872, 3286, 3692, 4116, 4521, 4940, 5346, 5763,
            6171, 6585, 6988, 7414, 7806, 8234, 8623, 9039, 9449, 9858, 10266, 10681, 11090, 11498,
            11912, 12320, 12726, 13131, 13545, 13953, 14364, 14774, 15178, 15595, 16001, 16414,
            16826, 17241, 17642, 18060, 18471, 18882, 19294, 19702, 20121, 20531, 20940, 21350,
            21758, 22163, 22581, 22991, 23401, 23816, 24226, 24632, 25045, 25452, 25855, 26277,
            26697, 27106, 27519, 27928, 28341, 28751, 29161, 29571, 29984, 30392, 30805, 31213,
            31626, 32036, 32450, 32855, 33274, 33684, 34095, 34498, 34916, 35325, 35735, 36149,
            36561, 36971, 37384, 37796, 38206, 38613, 39030, 39439, 39850, 40255, 40667, 41080,
            41483, 41894, 42311, 42715, 43127, 43539, 43959, 44364, 44775, 45190, 45605, 45995,
            46417, 46823, 47240, 47649, 48059, 48472, 48887, 49287, 49708, 50117, 50530, 50936,
            51351, 51761, 52174, 52572, 52994, 53403, 53817, 54220, 54634, 55043, 55461, 55856,
            56276, 56691, 57103, 57507, 57926, 58338, 58746, 59157,
        ],
        words: &[
            (
                0,
                "I won a brass crown in a game of dice",
                "賽の勝負で真鍮の冠を手に入れた",
            ),
            (
                2561,
                "I paid for my supper and lost it twice!",
                "夕飯を払って　二度もすった",
            ),
            (
                5861,
                "Old Nan took my coat and my silver spoon",
                "上着と銀の匙を取られたから",
            ),
            (
                8981,
                "So I bought her a share of the rising moon!",
                "代わりに昇る月を半分買ってやった",
            ),
            (
                12541,
                "Roll that penny, spin that star!",
                "硬貨を転がせ　星を回せ",
            ),
            (
                16101,
                "Who's the richest rogue at the bar?",
                "ここで一番の金持ちは誰だい",
            ),
            (
                19181,
                "Empty my pockets and take my shoes",
                "懐を空にして　靴まで持ってけ",
            ),
            (
                22141,
                "I've got a song that I can't lose!",
                "俺の歌だけは　取られやしない",
            ),
            (25481, "", ""),
            (25681, "Ha!", "ハッ！"),
            (
                31861,
                "Oh, I woke at dawn on a barrel of tea",
                "夜が明けりゃ　茶の樽でお目覚め",
            ),
            (
                35281,
                "With half of the moon and a biscuit for me",
                "手には月の半分と　ビスケット",
            ),
            (
                38541,
                "I traded the moon for a key of brass",
                "月を真鍮の鍵に替え",
            ),
            (
                41901,
                "And opened the door to another glass!",
                "開けた扉の先には　もう一杯！",
            ),
            (
                45201,
                "Roll that penny, spin that star!",
                "硬貨を転がせ　星を回せ",
            ),
            (
                48501,
                "Who's the richest rogue at the bar?",
                "ここで一番の金持ちは誰だい",
            ),
            (
                51641,
                "Empty my pockets and take my shoes",
                "懐を空にして　靴まで持ってけ",
            ),
            (
                54981,
                "I've got a song that I can't lose!",
                "俺の歌だけは　取られやしない",
            ),
            (58821, "", ""),
            (59100, "Ha!", "ハッ！"),
        ],
    },
    Song {
        name: "宵火航路",
        maker: "ACE Music",
        category: "主題歌",
        unlock: 20,
        beats: &[
            20, 632, 1271, 1885, 2518, 3137, 3766, 4393, 5023, 5648, 6275, 6916, 7523, 8151, 8774,
            9398, 10025, 10650, 11274, 11903, 12512, 13153, 13778, 14399, 15030, 15653, 16278,
            16903, 17528, 18153, 18778, 19410, 20033, 20663, 21287, 21912, 22531, 23153, 23778,
            24399, 25025, 25643, 26272, 26893, 27518, 28143, 28770, 29393, 30018, 30641, 31268,
            31891, 32518, 33143, 33768, 34393, 35020, 35643, 36268, 36891, 37518, 38143, 38768,
            39391, 40018, 40643, 41268, 41893, 42518, 43143, 43770, 44393, 45016, 45641, 46268,
            46893,
        ],
        words: &[
            (
                3308,
                "名もなき島に　陽が沈む",
                "The sun goes down on a nameless isle",
            ),
            (
                7448,
                "なくした名前を　呼ぶように",
                "Calling out a long lost name",
            ),
            (
                12848,
                "遠くの鐘が　鳴るたびに",
                "Every time the far bells ring",
            ),
            (
                17868,
                "心の隅が　あたたかい",
                "A corner of my heart grows warm",
            ),
            (
                26428,
                "宵火　宵火　波を越え",
                "Little light, across the waves",
            ),
            (
                28788,
                "ちぎれた空を　縫い合わせ",
                "Stitch together a tattered sky",
            ),
            (
                33798,
                "宵火　宵火　船を漕げ",
                "Little light, pull at the oars",
            ),
            (
                38808,
                "君の明日へ　灯を運べ",
                "Bear this fire into your dawn",
            ),
            (42518, "", ""),
        ],
    },
    Song {
        name: "Three Gulls",
        maker: "ACE Music",
        category: "舟歌",
        unlock: 2,
        beats: &[
            727, 1493, 2250, 3012, 3778, 4545, 5316, 6062, 6829, 7578, 8330, 9089, 9854, 10586,
            11349, 12120, 12869, 13596, 14373, 15124, 15879, 16634, 17381, 18144, 18894, 19655,
            20410, 21165, 21920, 22665, 23425, 24173, 24931, 25682, 26441, 27189, 27950, 28708,
            29462, 30205, 30977, 31736, 32469, 33223, 34001, 34749, 35498, 36260, 37032, 37765,
            38530, 39290, 40051, 40828, 41580, 42335, 43090, 43851, 44603, 45347, 46127, 46874,
            47626,
        ],
        words: &[
            (
                3935,
                "Three gulls flew where the compass broke",
                "羅針盤が壊れた所を　三羽のかもめが飛んだ",
            ),
            (
                7515,
                "One was silver, one was smoke",
                "一羽は銀色　一羽は煙",
            ),
            (
                10555,
                "One wore a bell on a crimson thread",
                "もう一羽は紅い糸に鈴をつけ",
            ),
            (
                13535,
                "She rang it twice and west we sped!",
                "二度鳴らすと　船は西へ飛んだ",
            ),
            (
                16895,
                "Ring us west on a sea of gold",
                "黄金の海を　西へと鳴らせ",
            ),
            (
                19839,
                "Ring us home before we're old!",
                "年を取る前に　家へ返しておくれ",
            ),
            (22895, "", ""),
            (
                26535,
                "When we were lost in a mile of grey",
                "一面の灰色に　迷ったときも",
            ),
            (
                30175,
                "A tiny bell taught night from day",
                "小さな鈴が　昼と夜を教えてくれた",
            ),
            (
                33135,
                "No chart of stars, no needle of steel",
                "星の海図も　鋼の針もない",
            ),
            (
                36195,
                "We let a bird command the wheel",
                "一羽の鳥に　舵を託した",
            ),
            (
                39283,
                "Ring us west on a sea of gold",
                "黄金の海を　西へと鳴らせ",
            ),
            (
                42463,
                "Ring us home before we're old!",
                "年を取る前に　家へ返しておくれ",
            ),
            (45585, "", ""),
        ],
    },
    Song {
        name: "三の釘",
        maker: "ACE Music",
        category: "船大工の唄",
        unlock: 4,
        beats: &[
            20, 591, 1165, 1736, 2308, 2873, 3446, 4023, 4598, 5161, 5748, 6313, 6901, 7466, 8055,
            8632, 9208, 9783, 10346, 10933, 11508, 12085, 12658, 13236, 13815, 14389, 14968, 15543,
            16117, 16697, 17273, 17848, 18425, 18998, 19571, 20148, 20723, 21300, 21873, 22446,
            23023, 23598, 24173, 24748, 25323, 25898, 26473, 27046, 27613, 28202, 28777, 29348,
            29923, 30500, 31059, 31638, 32222, 32790, 33372, 33933, 34522, 35096, 35673, 36246,
            36823, 37400, 37977, 38555, 39118, 39703, 40278, 40842, 41423, 42001,
        ],
        words: &[
            (3778, "一の釘　どんとこい", "First nail, strike it true"),
            (6478, "二の釘　どんとこい", "Second nail, strike it through"),
            (8738, "三の釘で　穴ふさげ", "Third nail, plug the leak"),
            (
                11318,
                "親父の拳が　飛んでくる",
                "Here comes the old man's fist",
            ),
            (
                13218,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (
                15978,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (18148, "", ""),
            (26978, "一の板　どんとこい", "First plank, drive it home"),
            (
                29498,
                "二の板　どんとこい",
                "Second plank, keep out the foam",
            ),
            (31538, "三の板で　水止めろ", "Third plank, stop the sea"),
            (
                34098,
                "魚がおへそを　くすぐるぞ",
                "Or a fish will tickle your belly",
            ),
            (
                37858,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (
                41538,
                "とんとん　とんとん　どんとこい",
                "Tap, tap, bring it down",
            ),
            (41788, "", ""),
        ],
    },
    Song {
        name: "酒のかわりに星を",
        maker: "ACE Music",
        category: "酒場歌",
        unlock: 3,
        beats: &[
            20, 632, 1322, 1983, 2670, 3344, 4018, 4692, 5429, 6103, 6842, 7520, 8208, 8861, 9538,
            10205, 10854, 11522, 12209, 12856, 13528, 14202, 14867, 15539, 16220, 16878, 17523,
            18203, 18865, 19531, 20201, 20879, 21558, 22221, 22897, 23571, 24230, 24914, 25607,
            26296, 26985, 27668, 28330, 29011, 29686, 30354, 31015, 31701, 32374, 33052, 33719,
            34397, 35062, 35738, 36411, 37089, 37761, 38438, 39096, 39787, 40454, 41124, 41794,
            42479, 43152, 43826, 44499, 45189, 45860, 46542, 47223, 47888, 48560, 49245, 49897,
            50568, 51242, 51951, 52609, 53302,
        ],
        words: &[
            (
                0,
                "酒のかわりに　星をくれ",
                "Give me a star instead of wine",
            ),
            (
                4314,
                "星のかわりに　歌をやる",
                "And for that star I'll sing to you",
            ),
            (
                9594,
                "手拍子ふたつ　そらみっつ",
                "Clap twice, now once again",
            ),
            (
                14934,
                "明日の風は　俺のもの",
                "Tomorrow's wind belongs to me",
            ),
            (19754, "ああ　いい夜だ", "What a night"),
            (
                26014,
                "金のかわりに　夢をくれ",
                "Give me a dream instead of gold",
            ),
            (
                31474,
                "夢のかわりに　船をやる",
                "And for that dream I'll give a ship",
            ),
            (
                38716,
                "手拍子ふたつ　そらみっつ",
                "Clap twice, now once again",
            ),
            (
                42174,
                "明日の海は　俺のもの",
                "Tomorrow's sea belongs to me",
            ),
        ],
    },
    Song {
        name: "Roll the Glass",
        maker: "ACE Music",
        category: "酒場歌",
        unlock: 8,
        beats: &[
            20, 465, 910, 1355, 1792, 2242, 2682, 3132, 3557, 4002, 4453, 4900, 5342, 5794, 6236,
            6677, 7133, 7677, 8130, 8583, 9037, 9490, 9943, 10396, 10849, 11302, 11755, 12208,
            12662, 13189, 13638, 14087, 14536, 14992, 15442, 15857, 16310, 16726, 17166, 17623,
            18069, 18514, 18964, 19436, 19913, 20394, 20849, 21307, 21750, 22197, 22643, 23096,
            23548, 24001, 24447, 24897, 25342, 25782, 26227, 26662, 27112, 27552, 28004, 28457,
            28904, 29356, 29800, 30245, 30696, 31240, 31693, 32146, 32599, 33132, 33573, 34015,
            34463, 34918, 35360, 35818, 36267, 36720, 37164, 37615, 38062, 38492, 38915, 39369,
            39822, 40274, 40713, 41166, 41629, 42082, 42535, 42972, 43441, 43907, 44381, 44843,
            45299, 45742, 46197, 46653, 47107, 47555, 48009, 48463, 48914, 49362, 49810, 50255,
            50709, 51165, 51608,
        ],
        words: &[
            (
                4572,
                "Roll the glass to the end of the table",
                "卓の端までグラスを転がせ",
            ),
            (
                9112,
                "Let it sail to the end of the world",
                "そのまま世界の果てまで行け",
            ),
            (
                12492,
                "Let it find us a captain who's able",
                "碇を上げて踊れるような",
            ),
            (
                16312,
                "To dance while the anchors are furled!",
                "そんな船長を探してくれ",
            ),
            (
                20272,
                "Swing to port, fall to starboard!",
                "左へ揺れて右へ倒れろ",
            ),
            (
                24072,
                "Drink to a deck that won't roll!",
                "揺れない甲板に乾杯だ",
            ),
            (27047, "", ""),
            (
                30372,
                "Pass a cup to the lass by the chimney",
                "暖炉の娘に　杯を回せ",
            ),
            (
                33852,
                "Pass the hat to the man by the door",
                "戸口の男に　帽子を回せ",
            ),
            (
                37352,
                "He's been trying to pay for his dinner",
                "あいつは晩飯の代金を",
            ),
            (
                40932,
                "With a coin that he drew on the floor!",
                "床に描いた硬貨で払うつもりだ",
            ),
            (
                44452,
                "Swing to port, fall to starboard!",
                "左へ揺れて右へ倒れろ",
            ),
            (
                48432,
                "Drink to a deck that won't roll!",
                "揺れない甲板に乾杯だ",
            ),
            (51270, "", ""),
            (51520, "Oh, oh!", "オー　オー！"),
        ],
    },
    Song {
        name: "貝殻の子守唄",
        maker: "ACE Music",
        category: "凪の唄",
        unlock: 10,
        beats: &[
            20, 669, 1318, 1967, 2616, 3265, 3914, 4563, 5273, 5922, 6561, 7220, 7879, 8492, 9150,
            9804, 10448, 11085, 11742, 12385, 13027, 13664, 14311, 14956, 15600, 16255, 16903,
            17547, 18211, 18850, 19488, 20120, 20790, 21428, 22072, 22722, 23376, 24019, 24669,
            25318, 25968, 26613, 27247, 27896, 28544, 29191, 29843, 30489, 31135, 31784, 32439,
            33087, 33766, 34418, 35066, 35717, 36375, 37026, 37681, 38342, 38994, 39639, 40297,
            40943, 41576, 42235, 42884, 43518, 44155, 44795, 45436, 46091, 46739, 47384, 48033,
            48685, 49318, 49976, 50611, 51279, 51920, 52568, 53232, 53878, 54545, 55179, 55858,
            56507, 57187,
        ],
        words: &[
            (3625, "眠れ　小さな　貝殻よ", "Sleep, little shell"),
            (8605, "波の枕に　身をまかせ", "On a pillow of waves"),
            (
                13785,
                "夢で　あの子の　耳にゆけ",
                "Visit a child's ear in a dream",
            ),
            (20485, "ゆらり揺られて　海の上", "Gently rocking on the sea"),
            (26785, "ゆらり揺られて　夢の中", "Gently rocking in a dream"),
            (32295, "", ""),
            (37445, "眠れ　小さな　貝殻よ", "Sleep, little shell"),
            (
                42225,
                "星の道しるべ　たどりつつ",
                "Follow the signs among the stars",
            ),
            (
                47325,
                "明日はあの子の　手のひらへ",
                "Tomorrow in the palm of a child",
            ),
            (53915, "", ""),
        ],
    },
    Song {
        name: "鯨の笛",
        maker: "ACE Music",
        category: "舟歌",
        unlock: 13,
        beats: &[
            22, 727, 1445, 2158, 2878, 3584, 4296, 5009, 5723, 6415, 7126, 7833, 8540, 9245, 9958,
            10657, 11360, 12070, 12779, 13487, 14214, 14930, 15629, 16362, 17068, 17764, 18462,
            19167, 19874, 20581, 21287, 21994, 22700, 23404, 24108, 24815, 25521, 26236, 26943,
            27653, 28375, 29098, 29817, 30520, 31225, 31933, 32641, 33346, 34033, 34738, 35437,
            36150, 36842, 37551, 38256, 38963, 39668, 40372, 41078, 41795, 42482, 43187, 43880,
            44587, 45294, 45997, 46701, 47412, 48128, 48823, 49537, 50255, 51020,
        ],
        words: &[
            (3753, "鯨の骨で　笛を吹く", "I play a flute of whalebone"),
            (8703, "", ""),
            (
                8933,
                "遠いみなとで　鐘が鳴る",
                "A bell rings in a distant port",
            ),
            (14193, "", ""),
            (
                14393,
                "空の魚も　歌う夜",
                "Even the fish in the sky sing tonight",
            ),
            (21113, "船の行く手に　花が咲く", "Flowers open in our wake"),
            (25683, "", ""),
            (
                27733,
                "水面の月に　穴ひとつ",
                "One hole in the moon on the water",
            ),
            (
                33333,
                "そこから吹いた　風の色",
                "And the colour of the wind blowing through",
            ),
            (
                38993,
                "空の魚も　歌う夜",
                "Even the fish in the sky sing tonight",
            ),
            (44033, "船の行く手に　花が咲く", "Flowers open in our wake"),
            (49903, "", ""),
        ],
    },
    Song {
        name: "ただいま　みなとの灯",
        maker: "ACE Music",
        category: "帰港歌",
        unlock: 1,
        beats: &[
            20, 662, 1306, 1955, 2603, 3246, 3896, 4545, 5195, 5849, 6481, 7132, 7786, 8439, 9073,
            9722, 10377, 11033, 11674, 12337, 12985, 13627, 14268, 14921, 15562, 16204, 16846,
            17492, 18136, 18770, 19415, 20063, 20701, 21346, 21982, 22619, 23258, 23908, 24554,
            25192, 25834, 26473, 27098, 27736, 28380, 29012, 29643, 30299, 30936, 31575, 32231,
            32880, 33530, 34176, 34826, 35475, 36123, 36764, 37413, 38060, 38706, 39355, 40001,
            40651, 41296, 41940, 42585, 43238, 43886, 44533, 45181, 45828,
        ],
        words: &[
            (0, "ただいま　ただいま", "Home at last, we're home"),
            (1813, "", ""),
            (
                2013,
                "ただいま　ただいま　みなとの灯",
                "Home at last, sweet harbor light",
            ),
            (
                5073,
                "小さなあかりを　連れてきた",
                "I brought a little flame with me",
            ),
            (
                12353,
                "ただいま　ただいま　丘の上",
                "Home at last, upon the hill",
            ),
            (
                15333,
                "まだあたたかい　パンの匂い",
                "The smell of bread still warm",
            ),
            (20573, "", ""),
            (
                20773,
                "みなとの坂を　駆け上がれ",
                "Run up the hill above the bay",
            ),
            (
                26313,
                "灯台守の　お出迎え",
                "The keeper waits to welcome us",
            ),
            (29161, "おお", "Oh!"),
            (
                31593,
                "ただいま　ただいま　みなとの灯",
                "Home at last, sweet harbor light",
            ),
            (
                36113,
                "また明日ねと　帆が揺れる",
                "The sail waves, see you tomorrow",
            ),
            (41493, "", ""),
        ],
    },
    Song {
        name: "Red Is the Rope",
        maker: "ACE Music",
        category: "嵐の舟歌",
        unlock: 16,
        beats: &[
            20, 476, 922, 1369, 1807, 2265, 2711, 3146, 3597, 4051, 4496, 4941, 5390, 5841, 6285,
            6722, 7181, 7629, 8074, 8523, 8967, 9418, 9866, 10313, 10759, 11208, 11654, 12102,
            12549, 13000, 13444, 13892, 14335, 14789, 15230, 15682, 16128, 16577, 17023, 17472,
            17916, 18366, 18813, 19259, 19707, 20154, 20602, 21049, 21497, 21940, 22393, 22837,
            23285, 23735, 24183, 24628, 25076, 25523, 25969, 26415, 26863, 27312, 27758, 28204,
            28655, 29098, 29547, 29993, 30439, 30887, 31326, 31773, 32221, 32668, 33112, 33563,
            34006, 34456, 34901, 35348, 35796, 36243, 36690, 37136, 37583, 38038, 38486, 38924,
            39369, 39820, 40267, 40713, 41159, 41608, 42056, 42500, 42949, 43397, 43843,
        ],
        words: &[
            (0, "Oh!", "オー！"),
            (
                13723,
                "Red is the rope and black is the rain",
                "綱は赤く　雨は黒い",
            ),
            (
                15703,
                "Iron in the sky, salt in the vein",
                "空には鉄　血には潮",
            ),
            (
                17463,
                "Strike the topsail, lash the wheel",
                "上帆を畳め　舵を縛れ",
            ),
            (19243, "Bring the thunder down to heel!", "雷さえも従わせろ"),
            (
                21263,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                22943,
                "Storm takes silver, the ship is mine!",
                "銀は嵐にくれてやる　船は俺のものだ",
            ),
            (
                24843,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                26523,
                "Storm takes silver, the ship is mine!",
                "銀は嵐にくれてやる　船は俺のものだ",
            ),
            (
                28203,
                "Wind off the bow, a wall to climb",
                "船首の風は　越えるべき壁",
            ),
            (
                29943,
                "A hammer on the mast, keeping time",
                "マストを槌で叩き　拍を刻め",
            ),
            (
                31783,
                "Pay no toll to the blood-red sea",
                "血の色の海に　銭など払うな",
            ),
            (
                33503,
                "Hell can wait for the likes of me",
                "地獄にゃしばらく　待ってもらう",
            ),
            (
                35303,
                "Hold, boys, hold the line!",
                "綱を放すな　持ちこたえろ",
            ),
            (
                37163,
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
    Song {
        name: "Walk Her Round",
        maker: "ACE Music",
        category: "錨巻き唄",
        unlock: 5,
        beats: &[
            18, 597, 1173, 1750, 2323, 2905, 3480, 4058, 4628, 5207, 5770, 6348, 6924, 7506, 8077,
            8659, 9230, 9808, 10384, 10960, 11540, 12113, 12697, 13272, 13848, 14424, 14996, 15580,
            16153, 16735, 17305, 17887, 18453, 19031, 19611, 20191, 20761, 21341, 21922, 22498,
            23074, 23652, 24230, 24804, 25382, 25958, 26534, 27108, 27688, 28268, 28842, 29418,
            29994, 30572, 31148, 31722, 32300, 32881, 33458, 34036, 34610, 35188, 35766, 36342,
            36917, 37494, 38060, 38639, 39218, 39800, 40378, 40953, 41531, 42112, 42689, 43271,
            43842, 44422, 44999, 45579,
        ],
        words: &[
            (
                3668,
                "錨は冷たい黒泥で眠ってる　回せ、回せ",
                "The anchor sleeps in the cold black mud, walk her round!",
            ),
            (
                9048,
                "足を踏み鳴らして叩き起こせ　回せ、回せ",
                "Wake her up with a stamp and a thud, walk her round!",
            ),
            (
                13046,
                "回れ、みんな、船倉に灯をのせて",
                "Round, crew, round, with a lamp in the hold",
            ),
            (
                15738,
                "回れ、みんな、闇と寒さを抜けて",
                "Round, crew, round, through the dark and the cold",
            ),
            (
                17908,
                "古い灯台へ、灯をもうひとつ",
                "One more light for the lighthouse old",
            ),
            (
                22388,
                "船尾に影、航跡を嗅ぎまわってる　回せ、回せ",
                "There's a shadow astern and it's sniffing our wake, walk her round!",
            ),
            (
                26908,
                "灯はふたつ、帰る港が待っている　回せ、回せ",
                "Two lights aboard and a home to make, walk her round!",
            ),
            (
                31828,
                "回れ、みんな、船倉に灯をのせて",
                "Round, crew, round, with a lamp in the hold",
            ),
            (
                34628,
                "回れ、みんな、闇と寒さを抜けて",
                "Round, crew, round, through the dark and the cold",
            ),
            (
                36348,
                "灯が二十で、夜明けは金色",
                "Twenty lights and the dawn turns gold",
            ),
            (39703, "", ""),
        ],
    },
];

pub const LENGTH: [f32; 15] = [
    39.69, 46.06, 59.35, 47.07, 48.36, 42.10, 53.66, 51.77, 57.78, 51.25, 46.04, 44.09, 54.74,
    50.02, 46.11,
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
