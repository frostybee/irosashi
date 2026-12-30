document.addEventListener('click', function(e) {
  var btn = e.target.closest('.kazari-block .kz-ln-btn');
  if (!btn) return;
  var block = btn.closest('.kazari-block');
  if (!block) return;
  var hidden = block.classList.toggle('kz-hide-ln');
  var label = hidden ? btn.getAttribute('data-show') : btn.getAttribute('data-hide');
  btn.setAttribute('data-tooltip', label);
  btn.setAttribute('aria-label', label);
});
