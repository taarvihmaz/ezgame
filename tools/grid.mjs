// Сетка карты: каждая клетка = один пиксель на экране игры.
// Клетка 1/24 градуса по долготе и 1/40 по широте (около 2.8 км).
export const GRID = (() => {
  const lon0 = -11, lon1 = 45, lat0 = 30, lat1 = 70.5;
  const dlon = 1 / 24, dlat = 1 / 40;
  return { lon0, lon1, lat0, lat1, dlon, dlat, cols: Math.round((lon1 - lon0) / dlon), rows: Math.round((lat1 - lat0) / dlat) };
})();
