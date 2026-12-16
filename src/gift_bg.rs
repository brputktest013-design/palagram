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
        "scared_cat" => &["gifts/bg/scared_cat_1.svg", "gifts/bg/scared_cat_2.svg", "gifts/bg/scared_cat_3.svg", "gifts/bg/scared_cat_4.svg", "gifts/bg/scared_cat_5.svg", "gifts/bg/scared_cat_6.svg"],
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

/// Фон выбирается по уровню улучшения: каждый уровень получает свой
/// настоящий backdrop/pattern из Telegram, затем набор зацикливается.
pub fn background_for(id: &str, level: i64) -> Option<&'static str> {
    let id = id.strip_prefix("tg_").unwrap_or(id);
    let list = list_for(id);
    if list.is_empty() {
        return None;
    }
    Some(list[(level.max(0) as usize) % list.len()])
}

fn variant_backdrop(id: &str, variant: &str) -> Option<(&'static str, &'static str)> {
    let pair = match (id, variant) {
        ("scared_cat", "endercat") => ("gifts/bg/scared_cat_1.svg", "Hunter Green"),
        ("scared_cat", "mentos") => ("gifts/bg/scared_cat_2.svg", "Moonstone"),
        ("scared_cat", "caustic") => ("gifts/bg/scared_cat_3.svg", "Jade Green"),
        ("scared_cat", "purrrple") => ("gifts/bg/scared_cat_4.svg", "Platinum"),
        ("scared_cat", "voodoo") => ("gifts/bg/scared_cat_5.svg", "Silver Blue"),
        ("scared_cat", "cat_nukem") => ("gifts/bg/scared_cat_6.svg", "Sky Blue"),
        ("scared_cat", "puss_in_boots") => ("gifts/bg/scared_cat_7.svg", "Jade Green"),
        ("scared_cat", "fern") => ("gifts/bg/scared_cat_8.svg", "Cappuccino"),
        ("scared_cat", "purrlion") => ("gifts/bg/scared_cat_10.svg", "Moonstone"),
        ("scared_cat", "esmeralda") => ("gifts/bg/scared_cat_12.svg", "Jade Green"),
        ("scared_cat", "virus") => ("gifts/bg/scared_cat_13.svg", "Malachite"),
        ("scared_cat", "creeper") => ("gifts/bg/scared_cat_16.svg", "Malachite"),
        ("scared_cat", "weedcat") => ("gifts/bg/scared_cat_17.svg", "Neon Blue"),
        ("scared_cat", "goodbye_kitty") => ("gifts/bg/scared_cat_19.svg", "Mystic Pearl"),
        ("scared_cat", "nebula") => ("gifts/bg/scared_cat_23.svg", "Fandango"),
        ("scared_cat", "jeopard") => ("gifts/bg/scared_cat_24.svg", "Persimmon"),
        ("scared_cat", "ranni") => ("gifts/bg/scared_cat_26.svg", "Jade Green"),
        ("scared_cat", "vampkitty") => ("gifts/bg/scared_cat_29.svg", "Shamrock Green"),
        ("scared_cat", "torracat") => ("gifts/bg/scared_cat_30.svg", "French Blue"),
        ("scared_cat", "azuki_siam") => ("gifts/bg/scared_cat_33.svg", "English Violet"),
        ("scared_cat", "cathulhu") => ("gifts/bg/scared_cat_34.svg", "Emerald"),
        ("scared_cat", "jaddy") => ("gifts/bg/scared_cat_36.svg", "Aquamarine"),
        ("scared_cat", "niko") => ("gifts/bg/scared_cat_38.svg", "Satin Gold"),
        ("scared_cat", "el_tigre") => ("gifts/bg/scared_cat_40.svg", "Turquoise"),
        ("scared_cat", "ruby") => ("gifts/bg/scared_cat_41.svg", "Pacific Cyan"),
        ("scared_cat", "pepe_paws") => ("gifts/bg/scared_cat_42.svg", "Mystic Pearl"),
        ("scared_cat", "nyan_cat") => ("gifts/bg/scared_cat_45.svg", "Cobalt Blue"),
        ("scared_cat", "celestia") => ("gifts/bg/scared_cat_47.svg", "Ivory White"),
        ("scared_cat", "vapurr") => ("gifts/bg/scared_cat_51.svg", "Steel Grey"),
        ("scared_cat", "garfield") => ("gifts/bg/scared_cat_52.svg", "Turquoise"),
        ("scared_cat", "copperclaw") => ("gifts/bg/scared_cat_54.svg", "Chocolate"),
        ("scared_cat", "obelisk") => ("gifts/bg/scared_cat_59.svg", "Battleship Grey"),
        ("scared_cat", "cookie") => ("gifts/bg/scared_cat_60.svg", "Coral Red"),
        ("scared_cat", "phantom") => ("gifts/bg/scared_cat_63.svg", "Caramel"),
        ("scared_cat", "blitzo") => ("gifts/bg/scared_cat_66.svg", "Carrot Juice"),
        ("scared_cat", "silver_napper") => ("gifts/bg/scared_cat_70.svg", "Orange"),
        ("scared_cat", "instacat") => ("gifts/bg/scared_cat_77.svg", "Burgundy"),
        ("scared_cat", "chili_whisk") => ("gifts/bg/scared_cat_80.svg", "Jade Green"),
        ("scared_cat", "gecko_cat") => ("gifts/bg/scared_cat_89.svg", "Steel Grey"),
        ("scared_cat", "misty_ash") => ("gifts/bg/scared_cat_101.svg", "Satin Gold"),
        ("scared_cat", "cat2o") => ("gifts/bg/scared_cat_111.svg", "Azure Blue"),
        ("scared_cat", "bipolar_cat") => ("gifts/bg/scared_cat_118.svg", "Orange"),
        ("scared_cat", "salem") => ("gifts/bg/scared_cat_131.svg", "Black"),
        ("scared_cat", "oreo") => ("gifts/bg/scared_cat_136.svg", "Cyberpunk"),
        ("scared_cat", "cake") => ("gifts/bg/scared_cat_141.svg", "Caramel"),
        ("scared_cat", "yolkster") => ("gifts/bg/scared_cat_146.svg", "English Violet"),
        ("scared_cat", "meowdas") => ("gifts/bg/scared_cat_154.svg", "Roman Silver"),
        _ => return None,
    };
    Some(pair)
}

fn variant_background(id: &str, variant: &str) -> Option<&'static str> {
    variant_backdrop(id, variant).map(|pair| pair.0)
}

/// Название фона Telegram для конкретной модели (для карточки улучшения).
pub fn background_name_for_variant(id: &str, variant: &str) -> Option<&'static str> {
    let id = id.strip_prefix("tg_").unwrap_or(id);
    variant_backdrop(id, variant.trim()).map(|pair| pair.1)
}

/// Фон конкретной модели, если для неё есть точная пара из Telegram.
pub fn background_for_variant(id: &str, variant: &str, level: i64) -> Option<&'static str> {
    let id = id.strip_prefix("tg_").unwrap_or(id);
    if let Some(path) = variant_background(id, variant.trim()) {
        return Some(path);
    }
    background_for(id, level)
}
