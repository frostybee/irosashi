document.addEventListener('click', function(e) {
  var btn = e.target.closest('.kazari-block .kz-wrap-btn');
  if (!btn) return;
  var block = btn.closest('.kazari-block');
  if (!block) return;
  var pre = block.querySelector('pre');
  if (!pre) return;
  var wrapped = pre.classList.toggle('wrap');
  if (wrapped) indentWrappedLines(pre, btn);
  btn.setAttribute('aria-pressed', wrapped);
  var label = wrapped ? btn.getAttribute('data-disable') : btn.getAttribute('data-enable');
  btn.setAttribute('data-tooltip', label);
  btn.setAttribute('aria-label', label);
});
// Blocks rendered with wrap already have --kz-indent on their indented lines.
function indentWrappedLines(pre, btn) {
  var preserve = btn.getAttribute('data-kz-preserve') !== 'false';
  var hanging = parseInt(btn.getAttribute('data-kz-hanging'), 10) || 0;
  pre.querySelectorAll('.kz-line:not(.kz-gap):not(summary *) .kz-code').forEach(function(code) {
    if (code.style.getPropertyValue('--kz-indent')) return;
    var indent = hanging;
    if (preserve) indent += code.textContent.match(/^[ \t]*/)[0].length;
    if (indent > 0) code.style.setProperty('--kz-indent', indent + 'ch');
  });
}
