//! Hands with more than one interpretation, and the one that counts.

use agari::context::{GameContext, WinType};
use agari::hand::Meld;
use agari::parse::parse_hand_with_aka;
use agari::scoring::{
    HandScore, NoScore, infer_winning_tile, score_all_interpretations, score_hand,
};
use agari::tile::{Honor, Tile};
use agari::yaku::Yaku;

fn tile(s: &str) -> Tile {
    Tile::try_from(s).unwrap()
}

fn tiles(s: &str) -> Vec<Tile> {
    s.split(',').map(tile).collect()
}

fn hand(s: &str) -> (Vec<Tile>, Vec<Meld>) {
    let parsed = parse_hand_with_aka(s).unwrap();
    let melds = parsed.called_melds.into_iter().map(|c| c.meld).collect();
    (parsed.tiles, melds)
}

fn score(s: &str, context: &GameContext) -> HandScore {
    let (tiles, melds) = hand(s);
    score_hand(&tiles, &melds, context).unwrap()
}

/// Dealer in the East round
fn dealer(win_type: WinType, winning_tile: &str) -> GameContext {
    GameContext::new(win_type, Honor::East, Honor::East).with_winning_tile(tile(winning_tile))
}

fn check(best: &HandScore, yaku: &[Yaku], han: u8, fu: u8, points: u32) {
    assert_eq!(best.yaku.yaku_list, yaku);
    assert_eq!(
        (
            best.score.han,
            best.score.fu.total,
            best.score.payment.total
        ),
        (han, fu, points)
    );
}

#[test]
fn suuankou_beats_a_counted_yakuman() {
    // 345p x3 is 14 han with the ura dora
    let context = GameContext::new(WinType::Tsumo, Honor::South, Honor::East)
        .double_riichi()
        .with_winning_tile(tile("7z"))
        .with_dora(tiles("3s,1m,2z"))
        .with_ura_dora(tiles("6z,6z,5s"));
    let best = score("333444555p77p777z", &context);
    check(&best, &[Yaku::Suuankou], 13, 50, 48000);
    assert!(!best.score.is_counted_yakuman);

    // The same with a closed kan
    let context = GameContext::new(WinType::Tsumo, Honor::East, Honor::South)
        .with_winning_tile(tile("8p"))
        .with_dora(tiles("6p,7p"));
    let best = score("[1111p]44777888999p", &context);
    assert_eq!(best.yaku.yaku_list, [Yaku::Suuankou]);
    assert!(!best.score.is_counted_yakuman);
}

#[test]
fn counted_yakuman_without_a_real_one_stays_counted() {
    let context = GameContext::new(WinType::Tsumo, Honor::East, Honor::West)
        .riichi()
        .ippatsu()
        .with_winning_tile(tile("7s"))
        .with_dora(tiles("1s,2s"))
        .with_ura_dora(tiles("3s,4s"));
    let best = score("22334455667788s", &context);
    assert!(best.score.is_counted_yakuman);
    assert!(best.yaku.yaku_list.contains(&Yaku::Ryanpeikou));
}

#[test]
fn higher_fu_when_points_and_han_tie() {
    let best = score("11112222334555m", &dealer(WinType::Ron, "5m"));
    check(&best, &[Yaku::Chinitsu], 6, 50, 18000);
}

#[test]
fn higher_fu_can_change_the_yaku() {
    // 9 han either way: triplets at 40 fu, or pinfu and iipeikou at 20 fu
    let best = score("11122223333444m", &dealer(WinType::Tsumo, "1m"));
    check(
        &best,
        &[Yaku::MenzenTsumo, Yaku::SanAnkou, Yaku::Chinitsu],
        9,
        40,
        24000,
    );
}

#[test]
fn fu_before_rounding_breaks_the_last_tie() {
    // Both are 4 han 60 fu: 56 with sanankou, 52 with sanshoku doukou
    let context = GameContext::new(WinType::Ron, Honor::East, Honor::South)
        .riichi()
        .with_winning_tile(tile("8p"));
    let best = score("55567888p888s[8888m]", &context);
    check(
        &best,
        &[Yaku::Riichi, Yaku::Tanyao, Yaku::SanAnkou],
        4,
        60,
        8000,
    );
    assert_eq!(best.score.fu.breakdown.raw_total, 56);
}

#[test]
fn ryanpeikou_beats_chiitoitsu() {
    let context = dealer(WinType::Tsumo, "7p").riichi();
    let best = score("556677p556677s11z", &context);
    check(
        &best,
        &[Yaku::Riichi, Yaku::MenzenTsumo, Yaku::Ryanpeikou],
        5,
        30,
        12000,
    );
}

#[test]
fn dora_in_called_melds_count() {
    let context = dealer(WinType::Ron, "4m").with_dora(tiles("1p,7z"));
    let best = score("234m55s678s(123p)(555z)", &context);
    assert_eq!(best.yaku.yaku_list, [Yaku::Yakuhai(Honor::White)]);
    assert_eq!(best.yaku.regular_dora, 4);
}

#[test]
fn no_score_says_why() {
    let context = dealer(WinType::Ron, "1m");

    let (tiles, melds) = hand("123m456p789s11223z");
    assert_eq!(
        score_hand(&tiles, &melds, &context).unwrap_err(),
        NoScore::NotAWinningHand
    );
    assert!(score_all_interpretations(&tiles, &melds, &context).is_empty());

    let (tiles, melds) = hand("123m456p33s789s(222z)");
    assert_eq!(
        score_hand(&tiles, &melds, &context).unwrap_err(),
        NoScore::NoYaku
    );
    assert_eq!(score_all_interpretations(&tiles, &melds, &context).len(), 1);
    assert_eq!(infer_winning_tile(&tiles, &melds, &context), None);
}

#[test]
fn inferred_winning_tile_is_the_lowest_of_the_best() {
    // 1m, 4m, 6m, 9m and 1p all give pinfu
    let context = GameContext::new(WinType::Tsumo, Honor::East, Honor::South).riichi();
    let (tiles, melds) = hand("123456789m12344p");
    assert_eq!(
        infer_winning_tile(&tiles, &melds, &context),
        Some(tile("1m"))
    );
}

#[test]
fn inferred_winning_tile_makes_the_better_yakuman() {
    let context = GameContext::new(WinType::Ron, Honor::East, Honor::South);
    let (tiles, melds) = hand("19m19p19s12345677z");
    assert_eq!(
        infer_winning_tile(&tiles, &melds, &context),
        Some(tile("7z"))
    );
}

#[test]
fn open_meld_makes_the_hand_open() {
    let best = score("456m789s11z(123p)(777z)", &dealer(WinType::Tsumo, "4m"));
    assert_eq!(best.yaku.yaku_list, [Yaku::Yakuhai(Honor::Red)]);
}

#[test]
fn five_melds_are_not_a_winning_hand() {
    let context = dealer(WinType::Ron, "1z");
    let (tiles, melds) = hand("11z(222m)(333m)(444m)(555m)(666m)");
    assert_eq!(
        score_hand(&tiles, &melds, &context).unwrap_err(),
        NoScore::NotAWinningHand
    );
}
