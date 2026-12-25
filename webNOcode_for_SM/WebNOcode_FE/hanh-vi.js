(function () {
  function khoi(id) {
    return document.querySelector('[data-id="' + id + '"]');
  }

  function danhDauMenu(trangId) {
    var trang = khoi(trangId);
    var menuId = (trang && trang.getAttribute('data-menu')) || trangId;
    document.querySelectorAll('[data-action="chuyen-trang"].muc-menu').forEach(function (n) {
      n.classList.toggle('dang-chon', n.getAttribute('data-target') === menuId);
    });
  }

  var hopThongBao = null;
  var hen = null;
  function thongBao(noiDung) {
    if (!hopThongBao) {
      hopThongBao = document.createElement('div');
      hopThongBao.className = 'thong-bao-nho';
      document.body.appendChild(hopThongBao);
    }
    hopThongBao.textContent = noiDung || 'Xong!';
    hopThongBao.hidden = false;
    clearTimeout(hen);
    hen = setTimeout(function () { hopThongBao.hidden = true; }, 2400);
  }

  document.addEventListener('click', function (e) {
    var nut = e.target.closest('[data-action]');
    if (!nut) return;
    var hanhVi = nut.getAttribute('data-action');
    var dich = nut.getAttribute('data-target');
    var k = dich ? khoi(dich) : null;

    if (hanhVi === 'mo' && k) k.hidden = false;
    else if (hanhVi === 'dong' && k) k.hidden = true;
    else if (hanhVi === 'bat-tat' && k) k.hidden = !k.hidden;
    else if (hanhVi === 'chuyen-trang' && k) {
      document.querySelectorAll('[data-page]').forEach(function (p) { p.hidden = true; });
      k.hidden = false;
      danhDauMenu(dich);
      window.scrollTo(0, 0);
    } else if (hanhVi === 'thong-bao') thongBao(nut.getAttribute('data-message'));
    else return;

    if (nut.tagName === 'A' || nut.tagName === 'BUTTON') e.preventDefault();
  });

  document.addEventListener('keydown', function (e) {
    if (e.key !== 'Escape') return;
    document.querySelectorAll('.o-bat-len').forEach(function (o) { o.hidden = true; });
  });

  var dau = document.querySelector('[data-page]:not([hidden])');
  if (dau) danhDauMenu(dau.getAttribute('data-id'));
})();
