/* 창으로 든 빛. 기울기와 색은 지금 시각에서 오고, 새 문장이 뜰 때만 한 번 움직인다. */
(() => {
  const canvas = document.querySelector('.light'), label = document.querySelector('[data-hour]');
  const gl = canvas.getContext('webgl', { alpha: false, antialias: false, preserveDrawingBuffer: true });
  const clock = () => { const d = new Date(); return d.getHours() + d.getMinutes() / 60; };
  const daylight = (h) => h >= 6.5 && h < 18.5;
  const tell = () => {
    const d = new Date(), h = d.getHours();
    label.textContent = (h < 12 ? '오전 ' : '오후 ') + (h % 12 || 12) + '시 ' + d.getMinutes() + '분의 ' + (daylight(clock()) ? '햇빛' : '달빛');
  };
  tell();
  if (!gl) { setInterval(tell, 30000); return; }
  const vert = 'attribute vec2 a; void main(){ gl_Position = vec4(a, 0., 1.); }';
  const frag = `precision highp float;
uniform vec2 res; uniform float lean, warm, moon, shift;
float hash(vec2 p){ return fract(sin(dot(p, vec2(41.3, 289.1))) * 43758.5453); }
float noise(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.-2.*f);
  return mix(mix(hash(i), hash(i+vec2(1,0)), f.x), mix(hash(i+vec2(0,1)), hash(i+vec2(1,1)), f.x), f.y); }
float bar(float x, float a, float b, float s){ return smoothstep(a-s, a+s, x) * (1. - smoothstep(b-s, b+s, x)); }
float glass(vec2 q){
  float soft = .006 + .022 * clamp(1. - q.y, 0., 1.);
  float cols = bar(q.x, .0, .235, soft) + bar(q.x, .265, .5, soft);
  float rows = bar(q.y, .0, .29, soft) + bar(q.y, .32, .61, soft) + bar(q.y, .64, .93, soft);
  return cols * rows;
}
float leaves(vec2 p){
  p = mat2(.8, -.6, .6, .8) * p; p += .06 * vec2(noise(p * 9.), noise(p * 9. + 31.));
  float n = noise(p * vec2(7., 19.)) * .55 + noise(p * vec2(15., 37.) + 7.) * .45;
  return smoothstep(.46, .7, n);
}
void main(){
  vec2 uv = gl_FragCoord.xy / res; float asp = res.x / res.y;
  vec2 p = vec2((uv.x - 1.) * asp, uv.y);
  vec2 q = vec2(p.x + .8 + lean * (uv.y - .5) + shift * .16, (uv.y - .06 + .22 * lean * p.x) / .98);
  q.x /= 1.25;
  vec2 lp = q + vec2(shift * .35, shift * .12);
  float shade = 1. - .6 * leaves(lp) * smoothstep(.25, .85, q.x * .9 + q.y * .75);
  float d = .0065;
  vec3 split = vec3(glass(q + vec2(d, 0.)), glass(q), glass(q - vec2(d, 0.))) * shade;
  vec3 wall = mix(vec3(.800, .872, .900), vec3(.735, .800, .880), moon);
  vec3 sun = mix(vec3(1., .992, .965), vec3(1., .905, .770), warm);
  sun = mix(sun, vec3(.925, .957, 1.), moon);
  vec3 col = mix(wall, sun, split);
  col += (hash(gl_FragCoord.xy) - .5) * .012;
  gl_FragColor = vec4(col, 1.);
}`;
  const build = (type, src) => { const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const prog = gl.createProgram();
  gl.attachShader(prog, build(gl.VERTEX_SHADER, vert)); gl.attachShader(prog, build(gl.FRAGMENT_SHADER, frag));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return;
  gl.useProgram(prog);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.bindAttribLocation(prog, 0, 'a');
  gl.vertexAttribPointer(gl.getAttribLocation(prog, 'a'), 2, gl.FLOAT, false, 0, 0);
  const at = (n) => gl.getUniformLocation(prog, n);
  const loc = { res: at('res'), lean: at('lean'), warm: at('warm'), moon: at('moon'), shift: at('shift') };
  let shift = 0, frame = 0;
  const draw = () => {
    const h = clock(), day = daylight(h), t = day ? (h - 6.5) / 12 : ((h + 24 - 18.5) % 24) / 12;
    const ratio = Math.min(devicePixelRatio || 1, 1.5), w = Math.round(canvas.clientWidth * ratio), k = Math.round(canvas.clientHeight * ratio);
    if (canvas.width !== w || canvas.height !== k) { canvas.width = w; canvas.height = k; }
    gl.viewport(0, 0, w, k);
    gl.uniform2f(loc.res, w, k);
    gl.uniform1f(loc.lean, 0.62 - t * 1.0);
    gl.uniform1f(loc.warm, Math.min(1, Math.abs(t - 0.5) * 2) ** 2);
    gl.uniform1f(loc.moon, day ? 0 : 1);
    gl.uniform1f(loc.shift, shift);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  };
  let turn = 1;
  window.moveLight = () => {
    cancelAnimationFrame(frame);
    const from = shift, to = turn * 0.5; turn = -turn;
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) { draw(); return; }
    const start = performance.now();
    const step = (now) => {
      const x = Math.min(1, (now - start) / 1600); shift = from + (to - from) * (1 - (1 - x) ** 4); draw();
      if (x < 1) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  };
  new ResizeObserver(draw).observe(canvas);
  setInterval(() => { tell(); draw(); }, 30000);
  draw();
})();
