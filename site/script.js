(function () {
  var toggle = document.querySelector('.menu-toggle');
  var navigation = document.querySelector('#site-nav');
  if (!toggle || !navigation) return;

  toggle.addEventListener('click', function () {
    var isOpen = navigation.classList.toggle('is-open');
    toggle.setAttribute('aria-expanded', String(isOpen));
    toggle.querySelector('.sr-only').textContent = isOpen ? 'Close navigation' : 'Open navigation';
  });

  navigation.addEventListener('click', function (event) {
    if (event.target.tagName !== 'A') return;
    navigation.classList.remove('is-open');
    toggle.setAttribute('aria-expanded', 'false');
    toggle.querySelector('.sr-only').textContent = 'Open navigation';
  });
})();
