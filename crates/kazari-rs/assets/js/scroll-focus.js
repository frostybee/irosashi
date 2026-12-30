// Lets keyboard users scroll long lines. A code area is a tab stop only while
// it is wider than its box.
(function () {
  if (!window.ResizeObserver) return;

  var watched = [];

  function update(pre) {
    if (pre.scrollWidth > pre.clientWidth + 1) {
      pre.setAttribute('tabindex', '0');
      pre.setAttribute('role', 'group');
      pre.setAttribute('aria-label', pre.getAttribute('data-kz-scroll-label'));
    } else {
      pre.removeAttribute('tabindex');
      pre.removeAttribute('role');
      pre.removeAttribute('aria-label');
    }
  }

  function updateAll() {
    watched.forEach(update);
  }

  function init() {
    // Runs on load and whenever a code area changes size or becomes visible.
    var observer = new ResizeObserver(function (entries) {
      entries.forEach(function (entry) { update(entry.target); });
    });
    document.querySelectorAll('.kazari-block pre[data-kz-scroll-label]').forEach(function (pre) {
      // The page made this one a tab stop itself.
      if (pre.hasAttribute('tabindex')) return;
      watched.push(pre);
      observer.observe(pre);
    });

    // A button or a late font can change the width of the lines alone.
    document.addEventListener('click', function (e) {
      var block = e.target.closest('.kazari-block');
      if (!block) return;
      requestAnimationFrame(function () {
        watched.forEach(function (pre) {
          if (block.contains(pre)) update(pre);
        });
      });
    });
    if (document.fonts) document.fonts.addEventListener('loadingdone', updateAll);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
