// AUTOZUK Web Worker (module worker) — runs batch sims, reports per-tile
import init, { simulate_tile_batch } from '../pkg/autozuk.js?v=7';

let wasmReady = false;

init('../pkg/autozuk_bg.wasm').then(() => {
  wasmReady = true;
  postMessage({ type: 'worker-ready' });
});

self.onmessage = async function(e) {
  const msg = e.data;

  if (msg.type === 'run-tiles') {
    if (!wasmReady) {
      postMessage({ type: 'error', error: 'WASM not ready' });
      return;
    }

    const {
      tiles, spawnCode,
      pillarS, pillarW, pillarN,
      loadoutKey, maxSims, maxTicks, batchId,
    } = msg;

    for (let ti = 0; ti < tiles.length; ti++) {
      const tile = tiles[ti];

      try {
        // Single WASM call: runs all sims, optimizes prayer, calculates damage
        const r = simulate_tile_batch(
          spawnCode, tile.x, tile.y,
          pillarS, pillarW, pillarN,
          loadoutKey, maxTicks, maxSims
        );

        if (r) {
          // Convert Float64Array damages to regular array
          const damages = r.damages ? Array.from(r.damages) : [];
          const prayer = r.prayer ? Array.from(r.prayer) : ['mage','mage','mage','mage'];

          postMessage({
            type: 'tile-result',
            batchId,
            tileIndex: ti,
            totalTiles: tiles.length,
            result: {
              x: tile.x, y: tile.y,
              avgDamage: r.avgDamage,
              over50Pct: r.over50Pct,
              avgTicks: r.avgTicks,
              avgTime: r.avgTime,
              prayer,
              invalidPct: r.invalidPct,
              totalSims: r.totalSims,
              deathPct: r.deathPct,
              markedDead: r.markedDead,
              damages,
              completionTicks: [],
            },
          });
        }
      } catch (err) {
        postMessage({
          type: 'tile-error',
          batchId,
          tileIndex: ti,
          tile: { x: tile.x, y: tile.y },
          error: err.message || String(err),
        });
      }

      // Yield every tile to keep message pump alive
      await new Promise(r => setTimeout(r, 0));
    }

    postMessage({ type: 'batch-done', batchId });
  }
};
