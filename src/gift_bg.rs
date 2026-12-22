/// 80 официальных цветов фонов Telegram (порядок как в конфиге xmas_stocking).
/// Новые seed с префиксом `v2:<n>` выбирают цвет `n % 80` и настоящий паттерн
/// подарка из `gifts/patterns/<id>.svg`; старые seed без префикса сохраняют
/// прежние SVG-фоны из `gifts/bg`.
pub const PALETTE: &[(&str, &str)] = &[
    ("Black", "#141418"),
    ("Electric Purple", "#a020f0"),
    ("Lavender", "#b57edc"),
    ("Cyberpunk", "#ff2e88"),
    ("Electric Indigo", "#6f00ff"),
    ("Neon Blue", "#1f51ff"),
    ("Navy Blue", "#0a2a66"),
    ("Sapphire", "#0f52ba"),
    ("Sky Blue", "#70b8f0"),
    ("Azure Blue", "#007fff"),
    ("Pacific Cyan", "#00a9c7"),
    ("Aquamarine", "#6fe0c8"),
    ("Pacific Green", "#1f9e83"),
    ("Emerald", "#2fbf71"),
    ("Mint Green", "#7fe0a8"),
    ("Malachite", "#0bda51"),
    ("Shamrock Green", "#009e60"),
    ("Lemongrass", "#9dc209"),
    ("Light Olive", "#a8b55a"),
    ("Satin Gold", "#d4a437"),
    ("Pure Gold", "#f2c230"),
    ("Amber", "#ffbf00"),
    ("Caramel", "#c68e17"),
    ("Orange", "#ff7f24"),
    ("Carrot Juice", "#ed9121"),
    ("Coral Red", "#ff5a4f"),
    ("Persimmon", "#ec5800"),
    ("Strawberry", "#f0507a"),
    ("Raspberry", "#d81b60"),
    ("Mystic Pearl", "#c9c6d8"),
    ("Fandango", "#b53389"),
    ("Dark Lilac", "#8d6cab"),
    ("English Violet", "#5b3f6b"),
    ("Moonstone", "#6fa9c4"),
    ("Pine Green", "#01796f"),
    ("Hunter Green", "#355e3b"),
    ("Pistachio", "#93c572"),
    ("Khaki Green", "#7a8b3a"),
    ("Desert Sand", "#d9b98f"),
    ("Cappuccino", "#b98d6f"),
    ("Rosewood", "#7a1f2b"),
    ("Ivory White", "#e8e2d0"),
    ("Platinum", "#c9c7c5"),
    ("Roman Silver", "#838996"),
    ("Steel Grey", "#6c7a86"),
    ("Silver Blue", "#6e91b3"),
    ("Burgundy", "#800020"),
    ("Indigo Dye", "#00416a"),
    ("Midnight Blue", "#191970"),
    ("Onyx Black", "#353839"),
    ("Battleship Grey", "#7d817d"),
    ("Purple", "#7a2bb8"),
    ("Grape", "#6f2da8"),
    ("Cobalt Blue", "#0047ab"),
    ("French Blue", "#0072bb"),
    ("Turquoise", "#40d0c8"),
    ("Jade Green", "#00a86b"),
    ("Copper", "#b87333"),
    ("Chestnut", "#954535"),
    ("Chocolate", "#7b4a2d"),
    ("Marine Blue", "#1f5f8b"),
    ("Tactical Pine", "#3b5323"),
    ("Gunship Green", "#4a5d23"),
    ("Dark Green", "#1f5c33"),
    ("Seal Brown", "#59260b"),
    ("Rifle Green", "#444c38"),
    ("Ranger Green", "#52613c"),
    ("Camo Green", "#6b7a55"),
    ("Feldgrau", "#4d5d53"),
    ("Gunmetal", "#3a454d"),
    ("Deep Cyan", "#008b8b"),
    ("Mexican Pink", "#e4007c"),
    ("Tomato", "#ff6347"),
    ("Fire Engine", "#ce2029"),
    ("Celtic Blue", "#246bce"),
    ("Old Gold", "#c9a83b"),
    ("Burnt Sienna", "#d9663d"),
    ("Carmine", "#a4161a"),
    ("Mustard", "#d9b23c"),
    ("French Violet", "#8806ce"),
];

/// Настоящие фоны подарочных карточек Telegram, собранные из публичных страниц t.me/nft.
/// Путь относительный: файлы копируются в `dist/gifts/bg` вместе с остальными подарками.
fn list_for(id: &str) -> &'static [&'static str] {
    match id {
        "algorithm_cup" => &["gifts/bg/algorithm_cup_1.svg", "gifts/bg/algorithm_cup_2.svg", "gifts/bg/algorithm_cup_3.svg", "gifts/bg/algorithm_cup_4.svg"],
        "artisan_brick" => &["gifts/bg/artisan_brick_1.svg", "gifts/bg/artisan_brick_2.svg", "gifts/bg/artisan_brick_3.svg", "gifts/bg/artisan_brick_4.svg"],
        "astral_shard" => &["gifts/bg/astral_shard_1.svg", "gifts/bg/astral_shard_2.svg", "gifts/bg/astral_shard_3.svg", "gifts/bg/astral_shard_4.svg"],
        "bday_candle" => &["gifts/bg/bday_candle_1.svg", "gifts/bg/bday_candle_2.svg", "gifts/bg/bday_candle_3.svg", "gifts/bg/bday_candle_4.svg"],
        "berry_box" => &["gifts/bg/berry_box_1.svg", "gifts/bg/berry_box_2.svg", "gifts/bg/berry_box_3.svg", "gifts/bg/berry_box_4.svg"],
        "big_year" => &["gifts/bg/big_year_1.svg", "gifts/bg/big_year_2.svg", "gifts/bg/big_year_3.svg", "gifts/bg/big_year_4.svg"],
        "bling_binky" => &["gifts/bg/bling_binky_1.svg", "gifts/bg/bling_binky_2.svg", "gifts/bg/bling_binky_3.svg", "gifts/bg/bling_binky_4.svg"],
        "bonded_ring" => &["gifts/bg/bonded_ring_1.svg", "gifts/bg/bonded_ring_2.svg", "gifts/bg/bonded_ring_3.svg", "gifts/bg/bonded_ring_4.svg"],
        "bow_tie" => &["gifts/bg/bow_tie_1.svg", "gifts/bg/bow_tie_2.svg", "gifts/bg/bow_tie_3.svg", "gifts/bg/bow_tie_4.svg"],
        "bunny_muffin" => &["gifts/bg/bunny_muffin_1.svg", "gifts/bg/bunny_muffin_2.svg", "gifts/bg/bunny_muffin_3.svg", "gifts/bg/bunny_muffin_4.svg"],
        "candy_cane" => &["gifts/bg/candy_cane_1.svg", "gifts/bg/candy_cane_2.svg", "gifts/bg/candy_cane_3.svg", "gifts/bg/candy_cane_4.svg"],
        "chill_flame" => &["gifts/bg/chill_flame_1.svg", "gifts/bg/chill_flame_2.svg", "gifts/bg/chill_flame_3.svg", "gifts/bg/chill_flame_4.svg"],
        "clover_pin" => &["gifts/bg/clover_pin_1.svg", "gifts/bg/clover_pin_2.svg", "gifts/bg/clover_pin_3.svg", "gifts/bg/clover_pin_4.svg"],
        "cookie_heart" => &["gifts/bg/cookie_heart_1.svg", "gifts/bg/cookie_heart_2.svg", "gifts/bg/cookie_heart_3.svg", "gifts/bg/cookie_heart_4.svg"],
        "crystal_ball" => &["gifts/bg/crystal_ball_1.svg", "gifts/bg/crystal_ball_2.svg", "gifts/bg/crystal_ball_3.svg", "gifts/bg/crystal_ball_4.svg"],
        "cupid_charm" => &["gifts/bg/cupid_charm_1.svg", "gifts/bg/cupid_charm_2.svg", "gifts/bg/cupid_charm_3.svg", "gifts/bg/cupid_charm_4.svg"],
        "desk_calendar" => &["gifts/bg/desk_calendar_1.svg", "gifts/bg/desk_calendar_2.svg", "gifts/bg/desk_calendar_3.svg", "gifts/bg/desk_calendar_4.svg"],
        "diamond_ring" => &["gifts/bg/diamond_ring_1.svg", "gifts/bg/diamond_ring_2.svg", "gifts/bg/diamond_ring_3.svg", "gifts/bg/diamond_ring_4.svg"],
        "durovs_cap" => &["gifts/bg/durovs_cap_1.svg", "gifts/bg/durovs_cap_2.svg", "gifts/bg/durovs_cap_3.svg", "gifts/bg/durovs_cap_4.svg"],
        "durovs_glasses" => &["gifts/bg/durovs_glasses_1.svg", "gifts/bg/durovs_glasses_2.svg", "gifts/bg/durovs_glasses_3.svg", "gifts/bg/durovs_glasses_4.svg"],
        "easter_egg" => &["gifts/bg/easter_egg_1.svg", "gifts/bg/easter_egg_2.svg", "gifts/bg/easter_egg_3.svg", "gifts/bg/easter_egg_4.svg"],
        "electric_skull" => &["gifts/bg/electric_skull_1.svg", "gifts/bg/electric_skull_2.svg", "gifts/bg/electric_skull_3.svg", "gifts/bg/electric_skull_4.svg"],
        "eternal_candle" => &["gifts/bg/eternal_candle_1.svg", "gifts/bg/eternal_candle_2.svg", "gifts/bg/eternal_candle_3.svg", "gifts/bg/eternal_candle_4.svg"],
        "eternal_rose" => &["gifts/bg/eternal_rose_1.svg", "gifts/bg/eternal_rose_2.svg", "gifts/bg/eternal_rose_3.svg", "gifts/bg/eternal_rose_4.svg"],
        "evil_eye" => &["gifts/bg/evil_eye_1.svg", "gifts/bg/evil_eye_2.svg", "gifts/bg/evil_eye_3.svg", "gifts/bg/evil_eye_4.svg"],
        "faith_amulet" => &["gifts/bg/faith_amulet_1.svg", "gifts/bg/faith_amulet_2.svg", "gifts/bg/faith_amulet_3.svg", "gifts/bg/faith_amulet_4.svg"],
        "flying_broom" => &["gifts/bg/flying_broom_1.svg", "gifts/bg/flying_broom_2.svg", "gifts/bg/flying_broom_3.svg", "gifts/bg/flying_broom_4.svg"],
        "fresh_socks" => &["gifts/bg/fresh_socks_1.svg", "gifts/bg/fresh_socks_2.svg", "gifts/bg/fresh_socks_3.svg", "gifts/bg/fresh_socks_4.svg"],
        "gem_signet" => &["gifts/bg/gem_signet_1.svg", "gifts/bg/gem_signet_2.svg", "gifts/bg/gem_signet_3.svg", "gifts/bg/gem_signet_4.svg"],
        "genie_lamp" => &["gifts/bg/genie_lamp_1.svg", "gifts/bg/genie_lamp_2.svg", "gifts/bg/genie_lamp_3.svg", "gifts/bg/genie_lamp_4.svg"],
        "ginger_cookie" => &["gifts/bg/ginger_cookie_1.svg", "gifts/bg/ginger_cookie_2.svg", "gifts/bg/ginger_cookie_3.svg", "gifts/bg/ginger_cookie_4.svg"],
        "hanging_star" => &["gifts/bg/hanging_star_1.svg", "gifts/bg/hanging_star_2.svg", "gifts/bg/hanging_star_3.svg"],
        "happy_brownie" => &["gifts/bg/happy_brownie_1.svg"],
        "heart_locket" => &["gifts/bg/heart_locket_1.svg"],
        "heroic_helmet" => &["gifts/bg/heroic_helmet_1.svg"],
        "hex_pot" => &["gifts/bg/hex_pot_1.svg"],
        "holiday_drink" => &["gifts/bg/holiday_drink_1.svg", "gifts/bg/holiday_drink_3.svg", "gifts/bg/holiday_drink_4.svg"],
        "homemade_cake" => &["gifts/bg/homemade_cake_1.svg", "gifts/bg/homemade_cake_2.svg", "gifts/bg/homemade_cake_3.svg", "gifts/bg/homemade_cake_4.svg"],
        "hypno_lollipop" => &["gifts/bg/hypno_lollipop_1.svg", "gifts/bg/hypno_lollipop_2.svg", "gifts/bg/hypno_lollipop_3.svg", "gifts/bg/hypno_lollipop_4.svg"],
        "ice_cream" => &["gifts/bg/ice_cream_1.svg", "gifts/bg/ice_cream_2.svg", "gifts/bg/ice_cream_3.svg", "gifts/bg/ice_cream_4.svg"],
        "instant_ramen" => &["gifts/bg/instant_ramen_1.svg", "gifts/bg/instant_ramen_2.svg", "gifts/bg/instant_ramen_3.svg", "gifts/bg/instant_ramen_4.svg"],
        "ion_gem" => &["gifts/bg/ion_gem_1.svg", "gifts/bg/ion_gem_2.svg", "gifts/bg/ion_gem_3.svg", "gifts/bg/ion_gem_4.svg"],
        "ionic_dryer" => &["gifts/bg/ionic_dryer_1.svg", "gifts/bg/ionic_dryer_2.svg", "gifts/bg/ionic_dryer_3.svg", "gifts/bg/ionic_dryer_4.svg"],
        "jackinthebox" => &["gifts/bg/jackinthebox_1.svg", "gifts/bg/jackinthebox_3.svg", "gifts/bg/jackinthebox_4.svg"],
        "jelly_bunny" => &["gifts/bg/jelly_bunny_1.svg", "gifts/bg/jelly_bunny_2.svg", "gifts/bg/jelly_bunny_3.svg", "gifts/bg/jelly_bunny_4.svg"],
        "jester_hat" => &["gifts/bg/jester_hat_1.svg", "gifts/bg/jester_hat_2.svg", "gifts/bg/jester_hat_3.svg", "gifts/bg/jester_hat_4.svg"],
        "jingle_bells" => &["gifts/bg/jingle_bells_1.svg", "gifts/bg/jingle_bells_2.svg", "gifts/bg/jingle_bells_3.svg", "gifts/bg/jingle_bells_4.svg"],
        "jolly_chimp" => &["gifts/bg/jolly_chimp_1.svg", "gifts/bg/jolly_chimp_2.svg", "gifts/bg/jolly_chimp_3.svg", "gifts/bg/jolly_chimp_4.svg"],
        "joyful_bundle" => &["gifts/bg/joyful_bundle_1.svg", "gifts/bg/joyful_bundle_2.svg", "gifts/bg/joyful_bundle_3.svg", "gifts/bg/joyful_bundle_4.svg"],
        "khabibs_papakha" => &["gifts/bg/khabibs_papakha_1.svg", "gifts/bg/khabibs_papakha_2.svg", "gifts/bg/khabibs_papakha_3.svg", "gifts/bg/khabibs_papakha_4.svg"],
        "kissed_frog" => &["gifts/bg/kissed_frog_1.svg", "gifts/bg/kissed_frog_2.svg", "gifts/bg/kissed_frog_3.svg", "gifts/bg/kissed_frog_4.svg"],
        "liberty_figure" => &["gifts/bg/liberty_figure_1.svg", "gifts/bg/liberty_figure_2.svg"],
        "light_sword" => &["gifts/bg/light_sword_1.svg"],
        "lol_pop" => &["gifts/bg/lol_pop_1.svg", "gifts/bg/lol_pop_2.svg", "gifts/bg/lol_pop_3.svg", "gifts/bg/lol_pop_4.svg"],
        "loot_bag" => &["gifts/bg/loot_bag_1.svg", "gifts/bg/loot_bag_2.svg", "gifts/bg/loot_bag_3.svg", "gifts/bg/loot_bag_4.svg"],
        "love_candle" => &["gifts/bg/love_candle_1.svg", "gifts/bg/love_candle_2.svg", "gifts/bg/love_candle_3.svg", "gifts/bg/love_candle_4.svg"],
        "love_potion" => &["gifts/bg/love_potion_1.svg", "gifts/bg/love_potion_2.svg", "gifts/bg/love_potion_3.svg", "gifts/bg/love_potion_4.svg"],
        "low_rider" => &["gifts/bg/low_rider_1.svg", "gifts/bg/low_rider_2.svg", "gifts/bg/low_rider_3.svg", "gifts/bg/low_rider_4.svg"],
        "lunar_snake" => &["gifts/bg/lunar_snake_1.svg", "gifts/bg/lunar_snake_2.svg", "gifts/bg/lunar_snake_3.svg", "gifts/bg/lunar_snake_4.svg"],
        "lush_bouquet" => &["gifts/bg/lush_bouquet_1.svg", "gifts/bg/lush_bouquet_2.svg", "gifts/bg/lush_bouquet_3.svg", "gifts/bg/lush_bouquet_4.svg"],
        "mad_pumpkin" => &["gifts/bg/mad_pumpkin_1.svg", "gifts/bg/mad_pumpkin_2.svg", "gifts/bg/mad_pumpkin_3.svg", "gifts/bg/mad_pumpkin_4.svg"],
        "magic_potion" => &["gifts/bg/magic_potion_1.svg", "gifts/bg/magic_potion_2.svg", "gifts/bg/magic_potion_3.svg", "gifts/bg/magic_potion_4.svg"],
        "mighty_arm" => &["gifts/bg/mighty_arm_1.svg", "gifts/bg/mighty_arm_2.svg", "gifts/bg/mighty_arm_3.svg", "gifts/bg/mighty_arm_4.svg"],
        "mini_oscar" => &["gifts/bg/mini_oscar_1.svg", "gifts/bg/mini_oscar_2.svg", "gifts/bg/mini_oscar_3.svg", "gifts/bg/mini_oscar_4.svg"],
        "money_pot" => &["gifts/bg/money_pot_1.svg", "gifts/bg/money_pot_2.svg", "gifts/bg/money_pot_3.svg", "gifts/bg/money_pot_4.svg"],
        "mood_pack" => &["gifts/bg/mood_pack_1.svg", "gifts/bg/mood_pack_2.svg", "gifts/bg/mood_pack_3.svg", "gifts/bg/mood_pack_4.svg"],
        "moon_pendant" => &["gifts/bg/moon_pendant_1.svg", "gifts/bg/moon_pendant_2.svg", "gifts/bg/moon_pendant_3.svg", "gifts/bg/moon_pendant_4.svg"],
        "mousse_cake" => &["gifts/bg/mousse_cake_1.svg", "gifts/bg/mousse_cake_2.svg", "gifts/bg/mousse_cake_3.svg", "gifts/bg/mousse_cake_4.svg"],
        "nail_bracelet" => &["gifts/bg/nail_bracelet_1.svg", "gifts/bg/nail_bracelet_2.svg", "gifts/bg/nail_bracelet_3.svg", "gifts/bg/nail_bracelet_4.svg"],
        "neko_helmet" => &["gifts/bg/neko_helmet_1.svg", "gifts/bg/neko_helmet_2.svg", "gifts/bg/neko_helmet_3.svg", "gifts/bg/neko_helmet_4.svg"],
        "party_sparkler" => &["gifts/bg/party_sparkler_1.svg", "gifts/bg/party_sparkler_2.svg", "gifts/bg/party_sparkler_3.svg", "gifts/bg/party_sparkler_4.svg"],
        "perfume_bottle" => &["gifts/bg/perfume_bottle_1.svg", "gifts/bg/perfume_bottle_2.svg", "gifts/bg/perfume_bottle_3.svg", "gifts/bg/perfume_bottle_4.svg"],
        "pet_snake" => &["gifts/bg/pet_snake_1.svg", "gifts/bg/pet_snake_2.svg", "gifts/bg/pet_snake_3.svg", "gifts/bg/pet_snake_4.svg"],
        "plush_pepe" => &["gifts/bg/plush_pepe_1.svg", "gifts/bg/plush_pepe_2.svg", "gifts/bg/plush_pepe_3.svg", "gifts/bg/plush_pepe_4.svg"],
        "pool_float" => &["gifts/bg/pool_float_1.svg", "gifts/bg/pool_float_2.svg", "gifts/bg/pool_float_3.svg", "gifts/bg/pool_float_4.svg"],
        "precious_peach" => &["gifts/bg/precious_peach_1.svg", "gifts/bg/precious_peach_2.svg", "gifts/bg/precious_peach_3.svg", "gifts/bg/precious_peach_4.svg"],
        "pretty_posy" => &["gifts/bg/pretty_posy_1.svg", "gifts/bg/pretty_posy_2.svg", "gifts/bg/pretty_posy_3.svg", "gifts/bg/pretty_posy_4.svg"],
        "rare_bird" => &["gifts/bg/rare_bird_1.svg", "gifts/bg/rare_bird_2.svg", "gifts/bg/rare_bird_3.svg", "gifts/bg/rare_bird_4.svg"],
        "record_player" => &["gifts/bg/record_player_1.svg", "gifts/bg/record_player_2.svg", "gifts/bg/record_player_3.svg", "gifts/bg/record_player_4.svg"],
        "restless_jar" => &["gifts/bg/restless_jar_1.svg", "gifts/bg/restless_jar_2.svg", "gifts/bg/restless_jar_3.svg", "gifts/bg/restless_jar_4.svg"],
        "sakura_flower" => &["gifts/bg/sakura_flower_1.svg", "gifts/bg/sakura_flower_2.svg", "gifts/bg/sakura_flower_3.svg", "gifts/bg/sakura_flower_4.svg"],
        "santa_hat" => &["gifts/bg/santa_hat_1.svg", "gifts/bg/santa_hat_2.svg", "gifts/bg/santa_hat_3.svg", "gifts/bg/santa_hat_4.svg"],
        "scared_cat" => &["gifts/bg/scared_cat_1.svg", "gifts/bg/scared_cat_2.svg", "gifts/bg/scared_cat_3.svg", "gifts/bg/scared_cat_4.svg", "gifts/bg/scared_cat_5.svg", "gifts/bg/scared_cat_6.svg", "gifts/bg/scared_cat_7.svg", "gifts/bg/scared_cat_8.svg", "gifts/bg/scared_cat_9.svg", "gifts/bg/scared_cat_10.svg", "gifts/bg/scared_cat_11.svg", "gifts/bg/scared_cat_12.svg", "gifts/bg/scared_cat_13.svg", "gifts/bg/scared_cat_14.svg", "gifts/bg/scared_cat_15.svg", "gifts/bg/scared_cat_16.svg", "gifts/bg/scared_cat_17.svg", "gifts/bg/scared_cat_18.svg", "gifts/bg/scared_cat_19.svg", "gifts/bg/scared_cat_20.svg", "gifts/bg/scared_cat_21.svg", "gifts/bg/scared_cat_22.svg", "gifts/bg/scared_cat_23.svg", "gifts/bg/scared_cat_24.svg", "gifts/bg/scared_cat_25.svg", "gifts/bg/scared_cat_26.svg", "gifts/bg/scared_cat_27.svg", "gifts/bg/scared_cat_28.svg", "gifts/bg/scared_cat_29.svg", "gifts/bg/scared_cat_30.svg", "gifts/bg/scared_cat_31.svg", "gifts/bg/scared_cat_32.svg", "gifts/bg/scared_cat_33.svg", "gifts/bg/scared_cat_34.svg", "gifts/bg/scared_cat_35.svg", "gifts/bg/scared_cat_36.svg", "gifts/bg/scared_cat_37.svg", "gifts/bg/scared_cat_38.svg", "gifts/bg/scared_cat_39.svg", "gifts/bg/scared_cat_40.svg", "gifts/bg/scared_cat_41.svg", "gifts/bg/scared_cat_43.svg", "gifts/bg/scared_cat_44.svg", "gifts/bg/scared_cat_45.svg", "gifts/bg/scared_cat_46.svg", "gifts/bg/scared_cat_47.svg", "gifts/bg/scared_cat_48.svg", "gifts/bg/scared_cat_49.svg", "gifts/bg/scared_cat_50.svg", "gifts/bg/scared_cat_51.svg", "gifts/bg/scared_cat_52.svg", "gifts/bg/scared_cat_53.svg", "gifts/bg/scared_cat_54.svg", "gifts/bg/scared_cat_55.svg", "gifts/bg/scared_cat_56.svg", "gifts/bg/scared_cat_57.svg", "gifts/bg/scared_cat_58.svg", "gifts/bg/scared_cat_59.svg", "gifts/bg/scared_cat_60.svg", "gifts/bg/scared_cat_61.svg", "gifts/bg/scared_cat_62.svg", "gifts/bg/scared_cat_63.svg", "gifts/bg/scared_cat_64.svg", "gifts/bg/scared_cat_65.svg", "gifts/bg/scared_cat_66.svg", "gifts/bg/scared_cat_67.svg", "gifts/bg/scared_cat_68.svg", "gifts/bg/scared_cat_69.svg", "gifts/bg/scared_cat_70.svg", "gifts/bg/scared_cat_71.svg", "gifts/bg/scared_cat_72.svg", "gifts/bg/scared_cat_73.svg", "gifts/bg/scared_cat_74.svg", "gifts/bg/scared_cat_75.svg", "gifts/bg/scared_cat_76.svg", "gifts/bg/scared_cat_77.svg", "gifts/bg/scared_cat_78.svg", "gifts/bg/scared_cat_79.svg", "gifts/bg/scared_cat_80.svg", "gifts/bg/scared_cat_81.svg", "gifts/bg/scared_cat_82.svg", "gifts/bg/scared_cat_83.svg", "gifts/bg/scared_cat_84.svg", "gifts/bg/scared_cat_85.svg", "gifts/bg/scared_cat_86.svg", "gifts/bg/scared_cat_87.svg", "gifts/bg/scared_cat_88.svg", "gifts/bg/scared_cat_89.svg", "gifts/bg/scared_cat_90.svg", "gifts/bg/scared_cat_91.svg", "gifts/bg/scared_cat_92.svg", "gifts/bg/scared_cat_93.svg", "gifts/bg/scared_cat_94.svg", "gifts/bg/scared_cat_95.svg", "gifts/bg/scared_cat_96.svg", "gifts/bg/scared_cat_97.svg", "gifts/bg/scared_cat_98.svg", "gifts/bg/scared_cat_99.svg", "gifts/bg/scared_cat_100.svg", "gifts/bg/scared_cat_101.svg", "gifts/bg/scared_cat_103.svg", "gifts/bg/scared_cat_104.svg", "gifts/bg/scared_cat_105.svg", "gifts/bg/scared_cat_106.svg", "gifts/bg/scared_cat_107.svg", "gifts/bg/scared_cat_108.svg", "gifts/bg/scared_cat_109.svg", "gifts/bg/scared_cat_110.svg", "gifts/bg/scared_cat_111.svg", "gifts/bg/scared_cat_115.svg", "gifts/bg/scared_cat_116.svg", "gifts/bg/scared_cat_117.svg", "gifts/bg/scared_cat_118.svg", "gifts/bg/scared_cat_119.svg", "gifts/bg/scared_cat_120.svg", "gifts/bg/scared_cat_121.svg", "gifts/bg/scared_cat_122.svg", "gifts/bg/scared_cat_123.svg", "gifts/bg/scared_cat_125.svg", "gifts/bg/scared_cat_126.svg", "gifts/bg/scared_cat_127.svg", "gifts/bg/scared_cat_128.svg", "gifts/bg/scared_cat_129.svg", "gifts/bg/scared_cat_130.svg", "gifts/bg/scared_cat_131.svg", "gifts/bg/scared_cat_132.svg", "gifts/bg/scared_cat_134.svg", "gifts/bg/scared_cat_135.svg", "gifts/bg/scared_cat_136.svg", "gifts/bg/scared_cat_137.svg", "gifts/bg/scared_cat_138.svg", "gifts/bg/scared_cat_139.svg", "gifts/bg/scared_cat_140.svg", "gifts/bg/scared_cat_141.svg", "gifts/bg/scared_cat_142.svg", "gifts/bg/scared_cat_143.svg", "gifts/bg/scared_cat_144.svg", "gifts/bg/scared_cat_145.svg", "gifts/bg/scared_cat_146.svg", "gifts/bg/scared_cat_147.svg", "gifts/bg/scared_cat_149.svg", "gifts/bg/scared_cat_150.svg", "gifts/bg/scared_cat_151.svg", "gifts/bg/scared_cat_152.svg", "gifts/bg/scared_cat_153.svg", "gifts/bg/scared_cat_154.svg", "gifts/bg/scared_cat_155.svg", "gifts/bg/scared_cat_156.svg", "gifts/bg/scared_cat_157.svg", "gifts/bg/scared_cat_158.svg", "gifts/bg/scared_cat_159.svg", "gifts/bg/scared_cat_160.svg", "gifts/bg/scared_cat_161.svg", "gifts/bg/scared_cat_162.svg", "gifts/bg/scared_cat_163.svg", "gifts/bg/scared_cat_164.svg", "gifts/bg/scared_cat_165.svg", "gifts/bg/scared_cat_166.svg", "gifts/bg/scared_cat_167.svg", "gifts/bg/scared_cat_169.svg", "gifts/bg/scared_cat_170.svg", "gifts/bg/scared_cat_171.svg", "gifts/bg/scared_cat_172.svg", "gifts/bg/scared_cat_173.svg", "gifts/bg/scared_cat_174.svg", "gifts/bg/scared_cat_175.svg", "gifts/bg/scared_cat_176.svg", "gifts/bg/scared_cat_177.svg", "gifts/bg/scared_cat_178.svg", "gifts/bg/scared_cat_179.svg", "gifts/bg/scared_cat_180.svg", "gifts/bg/scared_cat_181.svg", "gifts/bg/scared_cat_182.svg", "gifts/bg/scared_cat_183.svg", "gifts/bg/scared_cat_184.svg", "gifts/bg/scared_cat_185.svg", "gifts/bg/scared_cat_186.svg", "gifts/bg/scared_cat_187.svg", "gifts/bg/scared_cat_188.svg", "gifts/bg/scared_cat_189.svg", "gifts/bg/scared_cat_190.svg", "gifts/bg/scared_cat_191.svg", "gifts/bg/scared_cat_192.svg", "gifts/bg/scared_cat_193.svg", "gifts/bg/scared_cat_194.svg", "gifts/bg/scared_cat_195.svg", "gifts/bg/scared_cat_196.svg", "gifts/bg/scared_cat_199.svg", "gifts/bg/scared_cat_200.svg"],
        "sharp_tongue" => &["gifts/bg/sharp_tongue_1.svg", "gifts/bg/sharp_tongue_2.svg", "gifts/bg/sharp_tongue_3.svg", "gifts/bg/sharp_tongue_4.svg"],
        "signet_ring" => &["gifts/bg/signet_ring_1.svg", "gifts/bg/signet_ring_2.svg", "gifts/bg/signet_ring_3.svg", "gifts/bg/signet_ring_4.svg"],
        "skull_flower" => &["gifts/bg/skull_flower_1.svg", "gifts/bg/skull_flower_2.svg", "gifts/bg/skull_flower_3.svg", "gifts/bg/skull_flower_4.svg"],
        "sky_stilettos" => &["gifts/bg/sky_stilettos_1.svg", "gifts/bg/sky_stilettos_2.svg"],
        "sleigh_bell" => &["gifts/bg/sleigh_bell_1.svg"],
        "snake_box" => &["gifts/bg/snake_box_1.svg", "gifts/bg/snake_box_2.svg", "gifts/bg/snake_box_3.svg", "gifts/bg/snake_box_4.svg"],
        "snoop_cigar" => &["gifts/bg/snoop_cigar_1.svg", "gifts/bg/snoop_cigar_2.svg", "gifts/bg/snoop_cigar_3.svg", "gifts/bg/snoop_cigar_4.svg"],
        "snoop_dogg" => &["gifts/bg/snoop_dogg_1.svg", "gifts/bg/snoop_dogg_2.svg", "gifts/bg/snoop_dogg_3.svg", "gifts/bg/snoop_dogg_4.svg"],
        "snow_globe" => &["gifts/bg/snow_globe_1.svg", "gifts/bg/snow_globe_2.svg", "gifts/bg/snow_globe_3.svg", "gifts/bg/snow_globe_4.svg"],
        "snow_mittens" => &["gifts/bg/snow_mittens_1.svg", "gifts/bg/snow_mittens_2.svg", "gifts/bg/snow_mittens_3.svg", "gifts/bg/snow_mittens_4.svg"],
        "spiced_wine" => &["gifts/bg/spiced_wine_1.svg", "gifts/bg/spiced_wine_2.svg", "gifts/bg/spiced_wine_3.svg", "gifts/bg/spiced_wine_4.svg"],
        "spring_basket" => &["gifts/bg/spring_basket_1.svg", "gifts/bg/spring_basket_2.svg", "gifts/bg/spring_basket_3.svg", "gifts/bg/spring_basket_4.svg"],
        "spy_agaric" => &["gifts/bg/spy_agaric_1.svg", "gifts/bg/spy_agaric_2.svg"],
        "star_notepad" => &["gifts/bg/star_notepad_1.svg"],
        "stellar_rocket" => &["gifts/bg/stellar_rocket_1.svg"],
        "surge_board" => &["gifts/bg/surge_board_1.svg"],
        "swag_bag" => &["gifts/bg/swag_bag_1.svg", "gifts/bg/swag_bag_3.svg", "gifts/bg/swag_bag_4.svg"],
        "swiss_watch" => &["gifts/bg/swiss_watch_1.svg", "gifts/bg/swiss_watch_2.svg", "gifts/bg/swiss_watch_3.svg", "gifts/bg/swiss_watch_4.svg"],
        "tama_gadget" => &["gifts/bg/tama_gadget_1.svg", "gifts/bg/tama_gadget_2.svg", "gifts/bg/tama_gadget_3.svg", "gifts/bg/tama_gadget_4.svg"],
        "timeless_book" => &["gifts/bg/timeless_book_1.svg", "gifts/bg/timeless_book_2.svg", "gifts/bg/timeless_book_3.svg", "gifts/bg/timeless_book_4.svg"],
        "top_hat" => &["gifts/bg/top_hat_1.svg", "gifts/bg/top_hat_2.svg", "gifts/bg/top_hat_3.svg", "gifts/bg/top_hat_4.svg"],
        "toy_bear" => &["gifts/bg/toy_bear_1.svg", "gifts/bg/toy_bear_2.svg"],
        "trapped_heart" => &["gifts/bg/trapped_heart_1.svg"],
        "ufc_strike" => &["gifts/bg/ufc_strike_1.svg"],
        "valentine_box" => &["gifts/bg/valentine_box_1.svg"],
        "vice_cream" => &["gifts/bg/vice_cream_1.svg"],
        "victory_medal" => &["gifts/bg/victory_medal_1.svg"],
        "vintage_cigar" => &["gifts/bg/vintage_cigar_1.svg"],
        "voodoo_doll" => &["gifts/bg/voodoo_doll_1.svg"],
        "westside_sign" => &["gifts/bg/westside_sign_1.svg"],
        "whip_cupcake" => &["gifts/bg/whip_cupcake_1.svg"],
        "winter_wreath" => &["gifts/bg/winter_wreath_1.svg"],
        "witch_hat" => &["gifts/bg/witch_hat_1.svg"],
        "xmas_stocking" => &["gifts/bg/xmas_stocking_1.svg"],
        _ => &[],
    }
}

/// Стабильный seed для фона, не зависящий от модели подарка.
pub fn claim_seed(id: &str, tg: &str, ts: f64, num: i64) -> String {
    format!("{}:{}:{}:{}", id.trim(), tg.trim(), ts.max(0.0) as i64, num)
}

fn seed_hash(seed: &str) -> usize {
    let mut hash = 2166136261u32;
    for byte in seed.trim().bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16777619);
    }
    hash as usize
}

fn catalog_short(id: &str) -> &str {
    id.trim().strip_prefix("tg_").unwrap_or(id.trim())
}

/// Путь к прозрачному SVG только с паттерном подарка (без градиента).
/// У Scared Cat и кастомных подарков своего паттерна нет — для них
/// используются 189 настоящих SVG-фонов.
pub fn pattern_path_for(id: &str) -> Option<String> {
    let short = catalog_short(id);
    if short.is_empty() || short == "scared_cat" || list_for(short).is_empty() {
        return None;
    }
    Some(format!("gifts/patterns/{short}.svg"))
}

/// `v2:<n>` — новый формат seed для фонов из палитры. Старые seed
/// (числа, `base:*` и т.п.) продолжают выбирать прежние SVG.
fn v2_index(seed: &str) -> Option<usize> {
    let raw = seed.trim().strip_prefix("v2:")?;
    let n: usize = raw.parse().ok()?;
    Some(n % PALETTE.len())
}

fn legacy_list(id: &str) -> &'static [&'static str] {
    let own = list_for(catalog_short(id));
    if own.is_empty() {
        // Подарки, созданные в админ-панели (без собственного набора фонов),
        // используют все фоны Scared Cat.
        list_for("scared_cat")
    } else {
        own
    }
}

/// Настоящий фон Telegram для подарка. Выбирается независимо от модели:
/// по отдельному атрибуту `bg` (seed) из коллекционного подарка.
/// Для новых seed `v2:<n>` возвращает путь к pattern-only SVG подарка.
pub fn background_for_seed(id: &str, seed: &str) -> Option<String> {
    let seed = seed.trim();
    if let Some(pattern) = pattern_path_for(id) {
        if v2_index(seed).is_some() {
            return Some(pattern);
        }
    }
    let list = legacy_list(id);
    if list.is_empty() {
        return None;
    }
    if seed.is_empty() {
        return Some(list[0].to_string());
    }
    Some(list[seed_hash(seed) % list.len()].to_string())
}

/// Есть ли у seed готовый фон (SVG или паттерн из палитры).
pub fn has_backdrop_for_seed(id: &str, seed: &str) -> bool {
    pattern_path_for(id).is_some() && v2_index(seed).is_some()
        || !legacy_list(id).is_empty()
}

fn mix_hex(hex: &str, target: (u8, u8, u8), pct: u32) -> String {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return format!("#{hex}");
    }
    let parse = |range: std::ops::Range<usize>| u8::from_str_radix(&hex[range], 16).unwrap_or(0);
    let r = parse(0..2) as u32;
    let g = parse(2..4) as u32;
    let b = parse(4..6) as u32;
    let mix = |a: u32, t: u8| -> u32 {
        let t = t as u32;
        (a * (100 - pct) + t * pct + 50) / 100
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        mix(r, target.0),
        mix(g, target.1),
        mix(b, target.2)
    )
}

/// CSS-слои для `--gft-bg`: паттерн подарка поверх радиального градиента
/// выбранного цвета (v2) либо прежний цельный SVG-фон.
pub fn backdrop_css_for_seed(id: &str, seed: &str) -> Option<String> {
    let seed = seed.trim();
    if let (Some(pattern), Some(idx)) = (pattern_path_for(id), v2_index(seed)) {
        let (_, base) = PALETTE[idx];
        let top = mix_hex(base, (255, 255, 255), 30);
        let bottom = mix_hex(base, (0, 0, 0), 52);
        return Some(format!(
            "url('./{pattern}') center / 100% 100% no-repeat, radial-gradient(circle at 50% 34%, {top} 0%, {base} 58%, {bottom} 100%) center / cover no-repeat"
        ));
    }
    let path = background_for_seed(id, seed)?;
    Some(format!("url('./{path}') center / cover no-repeat"))
}

/// Фон для конкретного коллекционного подарка: отдельный атрибут `bg`
/// имеет приоритет, старые записи получают фон по независимому seed.
pub fn background_for_claim(id: &str, bg: &str, fallback_seed: &str) -> Option<String> {
    let seed = if bg.trim().is_empty() {
        fallback_seed
    } else {
        bg.trim()
    };
    background_for_seed(id, seed)
}

/// Старый helper для базовых карточек без коллекционного подарка.
pub fn background_for(id: &str, level: i64) -> Option<String> {
    background_for_seed(id, &format!("base:{level}"))
}

fn color_name_for_path(path: &str) -> Option<&'static str> {
    match path {
        "gifts/bg/scared_cat_1.svg" => Some("Hunter Green"),
        "gifts/bg/scared_cat_10.svg" => Some("Moonstone"),
        "gifts/bg/scared_cat_101.svg" => Some("Satin Gold"),
        "gifts/bg/scared_cat_111.svg" => Some("Azure Blue"),
        "gifts/bg/scared_cat_118.svg" => Some("Orange"),
        "gifts/bg/scared_cat_12.svg" => Some("Jade Green"),
        "gifts/bg/scared_cat_13.svg" => Some("Malachite"),
        "gifts/bg/scared_cat_131.svg" => Some("Black"),
        "gifts/bg/scared_cat_136.svg" => Some("Cyberpunk"),
        "gifts/bg/scared_cat_141.svg" => Some("Caramel"),
        "gifts/bg/scared_cat_146.svg" => Some("English Violet"),
        "gifts/bg/scared_cat_154.svg" => Some("Roman Silver"),
        "gifts/bg/scared_cat_16.svg" => Some("Malachite"),
        "gifts/bg/scared_cat_17.svg" => Some("Neon Blue"),
        "gifts/bg/scared_cat_19.svg" => Some("Mystic Pearl"),
        "gifts/bg/scared_cat_2.svg" => Some("Moonstone"),
        "gifts/bg/scared_cat_23.svg" => Some("Fandango"),
        "gifts/bg/scared_cat_24.svg" => Some("Persimmon"),
        "gifts/bg/scared_cat_26.svg" => Some("Jade Green"),
        "gifts/bg/scared_cat_29.svg" => Some("Shamrock Green"),
        "gifts/bg/scared_cat_3.svg" => Some("Jade Green"),
        "gifts/bg/scared_cat_30.svg" => Some("French Blue"),
        "gifts/bg/scared_cat_33.svg" => Some("English Violet"),
        "gifts/bg/scared_cat_34.svg" => Some("Emerald"),
        "gifts/bg/scared_cat_36.svg" => Some("Aquamarine"),
        "gifts/bg/scared_cat_38.svg" => Some("Satin Gold"),
        "gifts/bg/scared_cat_4.svg" => Some("Platinum"),
        "gifts/bg/scared_cat_40.svg" => Some("Turquoise"),
        "gifts/bg/scared_cat_41.svg" => Some("Pacific Cyan"),
        "gifts/bg/scared_cat_14.svg" => Some("Mystic Pearl"),
        "gifts/bg/scared_cat_45.svg" => Some("Cobalt Blue"),
        "gifts/bg/scared_cat_47.svg" => Some("Ivory White"),
        "gifts/bg/scared_cat_5.svg" => Some("Silver Blue"),
        "gifts/bg/scared_cat_51.svg" => Some("Steel Grey"),
        "gifts/bg/scared_cat_52.svg" => Some("Turquoise"),
        "gifts/bg/scared_cat_54.svg" => Some("Chocolate"),
        "gifts/bg/scared_cat_59.svg" => Some("Battleship Grey"),
        "gifts/bg/scared_cat_6.svg" => Some("Sky Blue"),
        "gifts/bg/scared_cat_60.svg" => Some("Coral Red"),
        "gifts/bg/scared_cat_63.svg" => Some("Caramel"),
        "gifts/bg/scared_cat_66.svg" => Some("Carrot Juice"),
        "gifts/bg/scared_cat_7.svg" => Some("Jade Green"),
        "gifts/bg/scared_cat_70.svg" => Some("Orange"),
        "gifts/bg/scared_cat_77.svg" => Some("Burgundy"),
        "gifts/bg/scared_cat_8.svg" => Some("Cappuccino"),
        "gifts/bg/scared_cat_80.svg" => Some("Jade Green"),
        "gifts/bg/scared_cat_89.svg" => Some("Steel Grey"),
        _ => None,
    }
}

/// Название фона Telegram (если известно), независимое от модели.
pub fn background_name_for_seed(id: &str, seed: &str) -> Option<&'static str> {
    let seed = seed.trim();
    if pattern_path_for(id).is_some() {
        if let Some(idx) = v2_index(seed) {
            return Some(PALETTE[idx].0);
        }
    }
    let path = background_for_seed(id, seed)?;
    color_name_for_path(&path).or(Some("Фон Telegram"))
}


#[cfg(test)]
mod tests {
    use super::*;

    fn scared_path(path: &str) -> bool {
        path.starts_with("gifts/bg/scared_cat_") && path.ends_with(".svg")
    }

    #[test]
    fn admin_gifts_use_all_scared_cat_backdrops() {
        let all = list_for("scared_cat");
        assert_eq!(all.len(), 189);
        for seed in 100000..100400 {
            let seed = seed.to_string();
            let custom = background_for_seed("g123admin", &seed).expect("fallback backdrop");
            let scared = background_for_seed("scared_cat", &seed).expect("scared backdrop");
            assert_eq!(custom, scared);
            assert!(scared_path(&custom));
            assert!(background_for_seed("g_custom", &seed).is_some());
            assert!(background_for_seed("tg_g123admin", &seed).is_some());
            // Собственный набор фонов у каталожных подарков сохраняется.
            let own = background_for_seed("durovs_cap", &seed).expect("own backdrop");
            assert!(own.starts_with("gifts/bg/durovs_cap_"));
        }
        let mut seen = std::collections::HashSet::new();
        for seed in 0..2000 {
            if let Some(path) = background_for_seed("g_custom", &seed.to_string()) {
                seen.insert(path);
            }
        }
        assert_eq!(seen.len(), all.len(), "доступны все 189 уникальных фонов Scared Cat");
        for path in seen {
            assert!(std::path::Path::new(&path).exists(), "нет файла {path}");
        }
    }

    #[test]
    fn v2_palette_backdrops_cover_all_catalog_gifts() {
        assert_eq!(PALETTE.len(), 80);
        let colors: std::collections::HashSet<&str> = PALETTE.iter().map(|(_, c)| *c).collect();
        assert_eq!(colors.len(), 80, "все цвета палитры уникальны");
        for seed in 0..80 {
            let seed = format!("v2:{seed}");
            let path = background_for_seed("durovs_cap", &seed).expect("pattern");
            assert_eq!(path, "gifts/patterns/durovs_cap.svg");
            let css = backdrop_css_for_seed("durovs_cap", &seed).expect("css");
            assert!(css.contains("url('./gifts/patterns/durovs_cap.svg')"));
            assert!(css.contains(PALETTE[seed[3..].parse::<usize>().unwrap()].1));
            assert_eq!(
                background_name_for_seed("durovs_cap", &seed),
                Some(PALETTE[seed[3..].parse::<usize>().unwrap()].0)
            );
        }
        assert_eq!(background_name_for_seed("durovs_cap", "v2:80"), Some("Black"));
        assert_eq!(background_name_for_seed("durovs_cap", "v2:81"), Some("Electric Purple"));
        let mut names = std::collections::HashSet::new();
        for seed in 0..80 {
            let _ = names.insert(background_name_for_seed("toy_bear", &format!("v2:{seed}")));
        }
        assert_eq!(names.len(), 80);
        // Старые seed без v2 не меняют прежние привязки.
        let legacy = background_for_seed("algorithm_cup", "123456").expect("legacy");
        assert!(legacy.starts_with("gifts/bg/algorithm_cup_"));
        assert!(std::path::Path::new(&legacy).exists());
        // Все 116 подарочных паттернов существуют; Scared Cat и кастомы их не используют.
        let mut patterns = 0;
        for sym in [
            "algorithm_cup", "artisan_brick", "astral_shard", "bday_candle", "berry_box",
            "big_year", "bling_binky", "bonded_ring", "bow_tie", "bunny_muffin", "candy_cane",
            "chill_flame", "clover_pin", "cookie_heart", "crystal_ball", "cupid_charm",
            "desk_calendar", "diamond_ring", "durovs_cap", "durovs_glasses", "easter_egg",
            "electric_skull", "eternal_candle", "eternal_rose", "evil_eye", "faith_amulet",
            "flying_broom", "fresh_socks", "gem_signet", "genie_lamp", "ginger_cookie",
            "hanging_star", "happy_brownie", "heart_locket", "heroic_helmet", "hex_pot",
            "holiday_drink", "homemade_cake", "hypno_lollipop", "ice_cream", "instant_ramen",
            "ion_gem", "ionic_dryer", "jackinthebox", "jelly_bunny", "jester_hat", "jingle_bells",
            "jolly_chimp", "joyful_bundle", "khabibs_papakha", "kissed_frog", "liberty_figure",
            "light_sword", "lol_pop", "loot_bag", "love_candle", "love_potion", "low_rider",
            "lunar_snake", "lush_bouquet", "mad_pumpkin", "magic_potion", "mighty_arm",
            "mini_oscar", "money_pot", "mood_pack", "moon_pendant", "mousse_cake", "nail_bracelet",
            "neko_helmet", "party_sparkler", "perfume_bottle", "pet_snake", "plush_pepe",
            "pool_float", "precious_peach", "pretty_posy", "rare_bird", "record_player",
            "restless_jar", "sakura_flower", "santa_hat", "sharp_tongue", "signet_ring",
            "skull_flower", "sky_stilettos", "sleigh_bell", "snake_box", "snoop_cigar",
            "snoop_dogg", "snow_globe", "snow_mittens", "spiced_wine", "spring_basket",
            "spy_agaric", "star_notepad", "stellar_rocket", "surge_board", "swag_bag",
            "swiss_watch", "tama_gadget", "timeless_book", "top_hat", "toy_bear", "trapped_heart",
            "ufc_strike", "valentine_box", "vice_cream", "victory_medal", "vintage_cigar",
            "voodoo_doll", "westside_sign", "whip_cupcake", "winter_wreath", "witch_hat",
            "xmas_stocking",
        ] {
            let path = pattern_path_for(sym).expect(sym);
            assert!(std::path::Path::new(&path).exists(), "нет {path}");
            assert!(backdrop_css_for_seed(sym, "v2:7").expect("css").contains(&path));
            let _ = sym;
            patterns += 1;
        }
        assert_eq!(patterns, 116);
        assert!(pattern_path_for("scared_cat").is_none());
        assert!(pattern_path_for("g_custom").is_none());
        assert!(pattern_path_for("input_key").is_none());
        // Scared Cat и кастомы с v2-семенем остаются на 189 настоящих фонах.
        let scared = background_for_seed("tg_scared_cat", "v2:3").expect("scared");
        assert!(scared_path(&scared));
        let custom = background_for_seed("g_custom", "v2:3").expect("custom");
        assert!(scared_path(&custom));
        assert!(backdrop_css_for_seed("scared_cat", "123").expect("css").contains("gifts/bg/scared_cat_"));
    }
}
