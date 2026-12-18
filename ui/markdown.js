// kleiner Markdown-Leser für die README (Überschriften, Listen, Tabellen, Code, Zitate, Links, Abbildungen)
const Markdown = (() => {
  function slug(s) {
    return s.toLowerCase().replace(/<[^>]+>/g, '').replace(/[`*_]/g, '').trim()
      .replace(/[^\p{L}\p{N}\s-]/gu, '').replace(/\s/g, '-');
  }

  function inline(s) {
    // Code-Abschnitte zuerst herausnehmen
    const codes = [];
    s = s.replace(/`([^`]+)`/g, (_, c) => { codes.push(c); return `\u0000${codes.length - 1}\u0000`; });
    s = esc(s);
    // Abbildungen der README (ui/docs/…): im Programm aus dem eingebetteten Ordner docs/ laden, nur relative Pfade
    s = s.replace(/!\[([^\]]*)\]\(([^)\s]+)\)/g, (all, t, u) => /^[\w./-]+$/.test(u) && !/^\/|\.\./.test(u)
      ? `<img class="md-img" alt="${t}" src="${u.replace(/^ui\//, '')}">` : '');
    s = s.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_, t, u) => `<a href="${u}" data-href="${u}">${t}</a>`);
    s = s.replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>');
    s = s.replace(/(^|[^*\w])\*([^*\s][^*]*)\*/g, '$1<em>$2</em>');
    s = s.replace(/(^|[\s(])(https?:\/\/[^\s<)]+)/g, '$1<a href="$2" data-href="$2">$2</a>');
    s = s.replace(/\u0000(\d+)\u0000/g, (_, i) => `<code>${esc(codes[+i])}</code>`);
    return s;
  }

  function render(md) {
    const lines = md.replace(/\r/g, '').split('\n');
    const out = [];
    const toc = [];
    let i = 0;
    const isTable = l => /^\s*\|.*\|\s*$/.test(l);
    while (i < lines.length) {
      let l = lines[i];
      if (/^```/.test(l)) {
        const buf = [];
        i++;
        while (i < lines.length && !/^```/.test(lines[i])) buf.push(lines[i++]);
        i++;
        out.push(`<pre><code>${esc(buf.join('\n'))}</code></pre>`);
        continue;
      }
      let m = l.match(/^(#{1,4})\s+(.*)$/);
      if (m) {
        const lvl = m[1].length, text = m[2].trim(), id = slug(text);
        if (lvl >= 2 && lvl <= 3) toc.push({ lvl, text: text.replace(/[`*]/g, ''), id });
        out.push(`<h${lvl} id="${esc(id)}">${inline(text)}</h${lvl}>`);
        i++;
        continue;
      }
      if (/^\s*(---|\*\*\*)\s*$/.test(l)) { out.push('<hr>'); i++; continue; }
      if (isTable(l) && i + 1 < lines.length && /^\s*\|[\s:|-]+\|\s*$/.test(lines[i + 1])) {
        const cells = r => r.trim().replace(/^\||\|$/g, '').split('|').map(c => c.trim());
        const head = cells(l);
        const align = cells(lines[i + 1]).map(c => /:$/.test(c) ? 'right' : '');
        i += 2;
        let t = '<table><thead><tr>' + head.map((c, k) => `<th style="text-align:${align[k] || 'left'}">${inline(c)}</th>`).join('') + '</tr></thead><tbody>';
        while (i < lines.length && isTable(lines[i])) {
          t += '<tr>' + cells(lines[i]).map((c, k) => `<td style="text-align:${align[k] || 'left'}">${inline(c)}</td>`).join('') + '</tr>';
          i++;
        }
        out.push(t + '</tbody></table>');
        continue;
      }
      if (/^>\s?/.test(l)) {
        const buf = [];
        while (i < lines.length && /^>\s?/.test(lines[i])) buf.push(lines[i++].replace(/^>\s?/, ''));
        out.push(`<blockquote>${inline(buf.join(' '))}</blockquote>`);
        continue;
      }
      if (/^\s*([-*]|\d+\.)\s+/.test(l)) {
        // verschachtelte Listen über die Einrückung
        const stack = [];
        let html = '';
        while (i < lines.length && (/^\s*([-*]|\d+\.)\s+/.test(lines[i]) || (/^\s{2,}\S/.test(lines[i]) && stack.length))) {
          const ln = lines[i];
          const mm = ln.match(/^(\s*)([-*]|\d+\.)\s+(.*)$/);
          if (!mm) { html += ' ' + inline(ln.trim()); i++; continue; }
          const ind = mm[1].length, ord = /\d/.test(mm[2]);
          while (stack.length && ind < stack[stack.length - 1].ind) { html += `</li></${stack.pop().tag}>`; }
          if (!stack.length || ind > stack[stack.length - 1].ind) {
            const tag = ord ? 'ol' : 'ul';
            stack.push({ ind, tag });
            html += `<${tag}><li>`;
          } else {
            html += '</li><li>';
          }
          html += inline(mm[3]);
          i++;
        }
        while (stack.length) html += `</li></${stack.pop().tag}>`;
        out.push(html);
        continue;
      }
      if (!l.trim()) { i++; continue; }
      const buf = [lines[i++].trim()];
      while (i < lines.length && lines[i].trim() && !/^(#{1,4}\s|```|>|\s*([-*]|\d+\.)\s+)/.test(lines[i]) && !isTable(lines[i])) buf.push(lines[i++].trim());
      out.push(`<p>${inline(buf.join(' '))}</p>`);
    }
    return { html: out.join('\n'), toc };
  }

  return { render, slug };
})();
