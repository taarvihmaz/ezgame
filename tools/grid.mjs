// Сетка карты: каждая клетка = один пиксель на экране игры.
// Клетка 1/12 градуса по долготе и 1/20 по широте (в три раза мельче первой версии).
export const GRID = (() => {
  const lon0 = -11, lon1 = 45, lat0 = 30, lat1 = 70.5;
  const dlon = 0.25 / 3, dlat = 0.05;
  return { lon0, lon1, lat0, lat1, dlon, dlat, cols: Math.round((lon1 - lon0) / dlon), rows: Math.round((lat1 - lat0) / dlat) };
})();
