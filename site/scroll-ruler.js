(function () {
  const ruler = document.querySelector('.lab-ruler');
  const scale = ruler.querySelector('.lab-scale');
  const scrub = ruler.querySelector('#scroll-scrub');
  const reading = ruler.querySelector('.lab-reading');
  const stops = [...ruler.querySelectorAll('.lab-stops a')].map(link => ({
    link,
    section: document.querySelector(link.hash),
    position: 0
  }));
  let scrollable = 0;
  let frame = 0;
  let active = -1;
  let lastPercent = -1;

  function render() {
    frame = 0;
    if (!scrollable || !ruler.offsetWidth) return;
    const progress = Math.min(1, Math.max(0, window.scrollY / scrollable));
    const percent = Math.round(progress * 100);
    scrub.value = Math.round(progress * scrub.max);
    scrub.style.setProperty('--progress', progress * 100 + '%');
    if (percent !== lastPercent) {
      const label = percent + '%';
      reading.value = String(percent).padStart(2, '0') + '%';
      scrub.setAttribute('aria-valuetext', label);
      lastPercent = percent;
    }

    const current = stops.reduce((index, stop, i) => progress + 0.002 >= stop.position ? i : index, 0);
    if (active !== current) {
      if (active >= 0) stops[active].link.removeAttribute('aria-current');
      stops[current].link.setAttribute('aria-current', 'location');
      active = current;
    }
  }

  function refresh() {
    scrollable = document.documentElement.scrollHeight - window.innerHeight;
    ruler.hidden = scrollable <= 0;
    if (ruler.hidden || !ruler.offsetWidth) return;

    // A section becomes useful as it enters the reading area. Leave space
    // between labels when the last sections both fit on one screen.
    const gap = 28 / scale.clientHeight;
    for (let i = stops.length - 1; i > 0; i--) {
      const stop = stops[i];
      const top = stop.section.getBoundingClientRect().top + window.scrollY;
      const start = (top - window.innerHeight * 0.28) / scrollable;
      const ceiling = i === stops.length - 1 ? 1 : stops[i + 1].position - gap;
      stop.position = Math.min(ceiling, Math.max(i * gap, start));
      stop.link.style.setProperty('--stop', stop.position * 100 + '%');
    }
    render();
  }

  function scrollFromScrub() {
    window.scrollTo({ top: scrollable * scrub.valueAsNumber / scrub.max, behavior: 'instant' });
    render();
  }

  scrub.addEventListener('input', scrollFromScrub);
  scrub.addEventListener('keydown', event => {
    const delta = { ArrowDown: 40, ArrowRight: 40, ArrowUp: -40, ArrowLeft: -40 }[event.key];
    if (!delta) return;
    event.preventDefault();
    scrub.value = scrub.valueAsNumber + delta;
    scrollFromScrub();
  });
  window.addEventListener('scroll', () => {
    if (!frame && !ruler.hidden) frame = requestAnimationFrame(render);
  }, { passive: true });
  window.addEventListener('resize', refresh);
  window.addEventListener('pageshow', refresh);
  refresh();
})();
