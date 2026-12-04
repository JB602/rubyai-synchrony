(function () {
  var toggle = document.querySelector('.menu-toggle');
  var navigation = document.querySelector('.site-nav');
  if (!toggle || !navigation) return;

  var label = toggle.querySelector('.sr-only');

  function setOpen(isOpen) {
    navigation.classList.toggle('is-open', isOpen);
    toggle.setAttribute('aria-expanded', String(isOpen));
    if (label) label.textContent = isOpen ? 'Close navigation' : 'Open navigation';
  }

  setOpen(navigation.classList.contains('is-open'));

  toggle.addEventListener('click', function () {
    setOpen(!navigation.classList.contains('is-open'));
  });

  navigation.addEventListener('click', function (event) {
    if (!event.target.closest('a')) return;
    setOpen(false);
  });

  function dismissOutside(event) {
    if (!navigation.classList.contains('is-open')) return;
    if (toggle.contains(event.target) || navigation.contains(event.target)) return;
    setOpen(false);
  }

  document.addEventListener('pointerdown', dismissOutside);
  document.addEventListener('focusin', dismissOutside);

  document.addEventListener('keydown', function (event) {
    if (event.key !== 'Escape' || !navigation.classList.contains('is-open')) return;
    setOpen(false);
    toggle.focus();
  });

  window.matchMedia('(max-width: 42rem)').addEventListener('change', function () {
    setOpen(false);
  });

  document.documentElement.classList.add('nav-enhanced');
})();
