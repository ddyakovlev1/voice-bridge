use voice_bridge::icons::{self, Icon};
use voice_bridge::theme::{self, Canvas};

fn lit(canvas: &Canvas, x: usize, y: usize) -> bool {
    canvas.pixel(x, y).a > 200
}

#[test]
fn mic_follows_lucide_geometry_on_24_grid() {
    let mut canvas = Canvas::new(24, 24);
    icons::draw(&mut canvas, Icon::Mic, 0.0, 0.0, 24.0, theme::ACCENT);
    // верх капсулы: дуга M12 2 ... — линия проходит через (12, 2)
    assert!(lit(&canvas, 12, 2), "верх капсулы");
    // низ держателя: a7 7 0 0 1-14 0 от (19,12) до (5,12) через (12,19)
    assert!(lit(&canvas, 12, 19), "дно дуги");
    // ножка: линия (12,19)-(12,22)
    assert!(lit(&canvas, 12, 21), "ножка");
    // внутри капсулы пусто (контур, не заливка), и вне иконки тоже
    assert!(!lit(&canvas, 12, 8), "внутри капсулы");
    assert!(!lit(&canvas, 1, 1), "угол");
    // боковые стенки капсулы на x = 9 и x = 15
    assert!(lit(&canvas, 9, 8) && lit(&canvas, 15, 8), "стенки");
    // цвет иконки — токен accent
    assert_eq!(canvas.pixel(12, 21).r, theme::ACCENT.r);
}

#[test]
fn chevron_left_points_left_with_vertex_at_x9() {
    let mut canvas = Canvas::new(24, 24);
    icons::draw(&mut canvas, Icon::ChevronLeft, 0.0, 0.0, 24.0, theme::INK_2);
    // путь m15 18-6-6 6-6: вершина (9, 12), концы (15, 18) и (15, 6)
    assert!(lit(&canvas, 9, 12), "вершина слева");
    assert!(lit(&canvas, 12, 15), "середина нижнего луча");
    assert!(lit(&canvas, 11, 9), "середина верхнего луча");
    // справа от вершины внутри угла и у правого края пусто: стрелка не смотрит вправо
    assert!(!lit(&canvas, 15, 12), "внутри угла");
    assert!(!lit(&canvas, 20, 12), "правый край");
}
