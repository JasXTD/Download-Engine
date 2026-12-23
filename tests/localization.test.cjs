const {test}=require('node:test');
const assert=require('node:assert/strict');
const {createHash}=require('node:crypto');
const fs=require('node:fs');
const path=require('node:path');
const vm=require('node:vm');
const {spawnSync}=require('node:child_process');
const root=path.resolve(__dirname,'..');
const read=file=>fs.readFileSync(path.join(root,file),'utf8');
const registry=JSON.parse(read('locales/languages.json'));
const languages=registry.map(language=>language.code);
const additional=JSON.parse(read('locales/additional.json'));
const extension=JSON.parse(read('locales/extension.json'));
const desktop=JSON.parse(read('locales/desktop.json'));

test('catalogs retain format placeholders, nonempty translations and referenced labels',()=>{
  for(const [kind,catalog,count] of [['desktop',desktop,3],['extension',extension,3],['additional',additional,languages.length-4]]) {
    const slots=text=>[...text.replaceAll('{{','').replaceAll('}}','').matchAll(/\{([^{}]*)\}/g)].map(m=>m[1]).sort();
    for(const [key,values] of Object.entries(catalog)) {
      assert.equal(values.length,count,key);
      for(const text of values) {
        assert.equal(typeof text,'string',key); assert(text.trim(),key);
        assert.deepEqual(slots(text),slots(key),`${kind}: ${key}`);
        assert(!text.includes('\ufffd'),`Invalid Unicode: ${key}`);
      }
    }
  }
  for(const key of new Set([...Object.keys(desktop),...Object.keys(extension)])) assert(additional[key],`Missing additional translations: ${key}`);
  const missing=[];
  for(const file of fs.readdirSync(path.join(root,'extension')).filter(f=>f.endsWith('.js') && !f.startsWith('i18n'))) {
    for(const match of read('extension/'+file).matchAll(/__xdL\.[tf]\(("(?:[^"\\]|\\.)*")/g)) {
      const key=JSON.parse(match[1]); if(!(key in extension)) missing.push(`${file}: ${key}`);
    }
  }
  const {files,production,labels}=require('../scripts/localization-source.cjs');
  for(const file of files(path.join(root,'src')).filter(f=>f.endsWith('.rs')&&!/tests\.rs$/.test(f))) {
    const source=production(fs.readFileSync(file,'utf8'));
    for(const label of labels(source)) {
      if(!(label.value in desktop)) missing.push(`${path.relative(root,file)}: ${label.value}`);
    }
  }
  assert.deepEqual(missing,[]);
});

test('label scanner keeps its place after char literals and finds wrapped and branch labels',()=>{
  const {literals,labels}=require('../scripts/localization-source.cjs');
  // A '"' once opened a string that ran to the next quote in the file, a literal that rustfmt
  // moved more than 30 characters past tr( was not read as a label, and neither were the
  // values that tr(if …) or tr(match …) choose between.
  const fixture=String.raw`fn detect<'a>(text: &'a str, ui: &mut Ui) -> &'a str {
    ui.label(tr("Between lifetimes"));
    let text = text.trim().trim_matches('"');
    let quotes = [b'"', '\"', '\'', '\\', '\u{22}', '😀'];
    'outer: loop {
        break 'outer;
    }
    ui.label(tr("After a quote char"));
    if let Some(folder) = folder {
        ui.selectable_value(&mut destination, folder, &name)
            .on_hover_text(
                folder.path.as_deref().unwrap_or(tr(
                                        "Wrapped under a deep indent",
                )),
            );
    }
    ui.label(tf!(
                                        "Wrapped format {count}",
        count = "not a label"
    ));
    ui.label(tr(if cfg!(windows) { "On Windows" } else { "Elsewhere" }));
    ui.label(tr(match kind {
        Kind::Plain if text == "a guard" => "Plain arm",
        Kind::Block => {
            "Block arm"
        }
        Kind::Call => other("an argument"),
        _ => &name,
    }));
    ui.label(tr(match text { "a pattern" => "Pattern arm", _ => "Fallback arm" }));
    let plain = if wide { "Outside tr" } else { "Also outside" };
    // tr("Only in a comment")
    let raw = format!("tr(\"Only in a string\") {}", r#"tr("Only in a raw string")"#);
    text
}`;
  assert.deepEqual(labels(fixture).map(label=>label.value),
    ['Between lifetimes','After a quote char','Wrapped under a deep indent','Wrapped format {count}',
      'On Windows','Elsewhere','Plain arm','Block arm','Pattern arm','Fallback arm']);
  assert.deepEqual(literals(fixture).map(literal=>literal.value),
    ['Between lifetimes','After a quote char','Wrapped under a deep indent','Wrapped format {count}','not a label',
      'On Windows','Elsewhere','a guard','Plain arm','Block arm','an argument','a pattern','Pattern arm','Fallback arm',
      'Outside tr','Also outside','tr("Only in a string") {}','tr("Only in a raw string")']);
});

async function runtime(uiLanguage='en-US',saved='system') {
  const listeners=[],writes=[];
  const context=vm.createContext({console,navigator:{language:uiLanguage},Event:class{constructor(type){this.type=type;}},
    dispatchEvent:event=>writes.push(event.type),
    chrome:{i18n:{getUILanguage:()=>uiLanguage},storage:{
      local:{get:async()=>({displayLanguage:saved}),set:async v=>writes.push(v)},
      onChanged:{addListener:fn=>listeners.push(fn)}
    }}});
  for(const file of ['i18n-catalog.js','i18n.js']) vm.runInContext(read('extension/'+file),context);
  await context.IDMI18n.ready;
  return {context,locale:context.IDMI18n,listeners,writes};
}

test('popup and link picker share size units and keep their own unknown-size labels',async()=>{
  const {locale}=await runtime('de-DE');
  const unknown=locale.t('Size unknown');
  for(const value of [null,undefined,0,-1,3.5,Number.MAX_SAFE_INTEGER+1]){
    assert.equal(locale.sizeLabel(value,'—'),'—');
    assert.equal(locale.sizeLabel(value,unknown),unknown);
  }
  for(const [size,label] of [[1,'1 B'],[1023,'1023 B'],[1024,'1.0 KB'],[1536,'1.5 KB'],[2**20,'1.0 MB'],[2**30,'1.0 GB'],[2**40,'1.0 TB'],[2**50,'1024.0 TB']]){
    assert.equal(locale.sizeLabel(size,unknown),label);
  }
});
test('extension page startup errors are displayed as text even before initialization finishes',async()=>{
  const {locale,context}=await runtime();
  const output={dataset:{}},logged=[];
  context.console={error:value=>logged.push(value)};
  context.document={getElementById:id=>id==='status'?output:null};
  const error=Error('<input hidden>');
  locale.showPageError(error);
  assert.equal(output.textContent,error.message);
  assert.equal(output.dataset.error,'true');
  assert.equal(output.innerHTML,undefined);
  context.document.getElementById=()=>null;
  locale.showPageError(error);
  assert.deepEqual(logged,[error,error]);
});
test('extension language override persists, follows browser scripts/regions and falls back safely',async()=>{
  for(const [browser,expected] of [['zh-Hans-HK','zh-CN'],['zh-HK','zh-TW'],['zh-Hant-CN','zh-TW'],['ms-MY','ms'],['ja-JP','ja'],['ko-KR','ko'],['vi-VN','vi'],['th-TH','th'],['pl-PL','pl'],['ru-RU','ru'],['uk-UA','uk'],['ar-SA','ar'],['ar-EG','ar'],['de-DE','de'],['de-AT','de'],['de_CH','de-CH'],['de-Latn-CH','de-CH'],['fr-FR','fr'],['fr-CH','fr'],['sv-SE','sv'],['nb-NO','no'],['no-NO','no'],['it-IT','it'],['it_CH','it'],['rm-CH','rm'],['rm_Latn_CH','rm'],['nn-NO','en'],['es-ES','en']]) {
    const {locale}=await runtime(browser); assert.equal(locale.language,expected);
  }
  for(const lang of languages) {
    const {locale,writes,listeners}=await runtime('zz-ZZ',lang);
    assert.equal(locale.language,lang);
    const index=languages.indexOf(lang);
    const expected=index===0?'Download video':index<4?extension['Download video'][index-1]:additional['Download video'][index-4];
    assert.equal(locale.t('Download video'),expected);
    const userValue='<script>Settings</script> {0} 你好 & a.zip';
    assert.equal(locale.t(userValue),userValue);
    assert(locale.f('Found {0} {1}. Review them in the new tab.',12,userValue).includes(userValue));
    await locale.setLanguage('zh-TW'); assert.equal(writes[0].displayLanguage,'zh-TW');
    await assert.rejects(locale.setLanguage('../en'),/Invalid/);
    listeners[0]({displayLanguage:{newValue:'ms'}},'local'); assert.equal(locale.language,'ms');
    listeners[0]({displayLanguage:{newValue:'en'}},'session'); assert.equal(locale.language,'ms');
    listeners[0]({displayLanguage:{}},'local'); assert.equal(locale.language,'en');
  }
});

test('generated extension metadata is current and every browser loads localization before consumers',()=>{
  const result=spawnSync(process.execPath,[path.join(root,'scripts/Build-Locales.cjs'),'--check'],{encoding:'utf8'});
  assert.equal(result.status,0,result.stderr);
  const english=JSON.parse(read('extension/_locales/en/messages.json'));
  for(const lang of languages) {
    const messages=JSON.parse(read(`extension/_locales/${lang.replace('-','_')}/messages.json`));
    assert.deepEqual(Object.keys(messages),Object.keys(english));
    assert(messages.extensionDescription.message.length>10);
  }
  for(const {code,extensionAliases=[]} of registry) for(const alias of extensionAliases) {
    assert.equal(read(`extension/_locales/${alias}/messages.json`),read(`extension/_locales/${code.replace('-','_')}/messages.json`));
  }
  for(const variant of ['chromium','firefox']) {
    const manifest=JSON.parse(read(`extension/manifest.${variant}.json`));
    assert.equal(manifest.default_locale,'en'); assert.equal(manifest.name,'__MSG_extensionName__');
  }
  const localization=['i18n-catalog.js','i18n.js'];
  const worker=read('extension/background.js');
  const imports=/importScripts\(([^)]+)\)/.exec(worker);
  assert(imports && imports.index<worker.indexOf('const __xdL'));
  assert.deepEqual(JSON.parse('['+imports[1]+']').slice(0,2),localization);
  assert.deepEqual(JSON.parse(read('extension/manifest.firefox.json')).background.scripts.slice(0,2),localization);
  for(const file of ['popup','login','links']) {
    const html=read(`extension/${file}.html`);
    const scripts=Array.from(html.matchAll(/<script\s+src="([^"]+)"/g),match=>match[1]);
    assert.deepEqual(scripts.slice(0,2),localization,file);
    assert(scripts.includes(`${file}.js`),file);
  }
  for(const file of ['popup','login','links','video-button']) {
    assert.match(read(`extension/${file}.js`), /\(async \(\) => \{\s*"use strict";\s*await globalThis\.IDMI18n\?\.ready;/, `${file} must retain strict mode before asynchronous initialization`);
  }
  require('../extension/i18n.js');
  require('../extension/core.js');require('../extension/page-links.js');
  assert(!globalThis.IDMPageLinks.collect.toString().includes('__xdL'),'Serialized page collector must not depend on extension globals');
});

test('translated guides preserve stable topic order/count and executable code examples',()=>{
  const english=read('docs/user-guide.md').split(/\r?\n## /).slice(1);
  assert.equal(english.length,13);
  for(const lang of languages.slice(1)) {
    const topics=read(`docs/locales/${lang}/user-guide.md`).split(/\r?\n## /).slice(1);
    assert.equal(topics.length,english.length);
    assert(topics[7].includes('xd.queues()')); assert(topics[7].includes('event.downloads'));
    assert(topics[8].includes('.\\de-cli.exe --help'));
    assert(topics.every(topic=>topic.includes('### ')));
  }
});

function ini(text) {
  const entries={};let section='';
  for(const line of text.replace(/^\ufeff/,'').split(/\r?\n/)) {
    if(line.startsWith('[')){section=line;continue;}
    const m=/^(\w+)=(.*)$/.exec(line);if(m)entries[section+':'+m[1]]=m[2];
  }
  return entries;
}
test('installer translations cover compiler messages and preserve substitution tokens',()=>{
  const englishFile = registry[0].installer;
  const reference = fs.readFileSync(path.join(root, 'installer/languages', englishFile));
  const provenance = JSON.parse(read('installer/languages/provenance.json')).find(entry => entry.file === englishFile);
  assert.ok(provenance, `Missing provenance for ${englishFile}`);
  assert.equal(createHash('sha256').update(reference).digest('hex').toUpperCase(), provenance.sha256, englishFile);

  const references = new Set([reference.toString('utf8')]);
  const compiler = path.join(root, 'artifacts/build-tools/InnoSetup/Default.isl');
  if (fs.existsSync(compiler)) references.add(fs.readFileSync(compiler, 'utf8'));
  const slots = value => (value.match(/%[1-9]/g) || []).sort();
  for (const text of references) {
    const messages = Object.entries(ini(text)).filter(([key, value]) => key.startsWith('[Messages]:') && value);
    assert.ok(messages.length, 'The English installer reference has no messages');
    for (const {installer: file} of registry.slice(1)) {
      const translated = ini(read('installer/languages/' + file));
      for (const [key, value] of messages) {
        assert.ok(translated[key], `${file} missing ${key}`);
        assert.deepEqual(slots(translated[key]), slots(value), `${file}: ${key}`);
      }
    }
  }
  for(const lang of languages) assert.equal(JSON.parse(read(`installer/languages/${lang}.json`)),lang);
});
