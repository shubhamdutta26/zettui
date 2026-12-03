import json
import os
import shutil
from pathlib import Path
from playwright.sync_api import sync_playwright
p=Path(__file__).resolve().parents[1] / 'src/graph/web/analytics.html'
a=dict(words_added=123,words_deleted=2,characters_added=700,characters_deleted=10)
period=dict(start='2026-11-29',end='2026-11-29',totals=a,days=1,average=123)
data=dict(today='2026-11-29',theme=dict(name='Everforest',bg='#202428',panel='#2c343a',text='#e0e5e8',muted='#a9b2ba',border='#45515a',accent='#83bcb6',warning='#dba97b'),daily={'2026-11-29':a},periods=[period]*5,streaks=dict(current=1,longest=1),goals=[dict(written=123,target=500,remaining=377,percent=24),None])
html=p.read_text().replace('__ZETTUI_ANALYTICS_JSON__',json.dumps(data))
with sync_playwright() as pw:
 b=pw.chromium.launch(executable_path=os.environ.get('CHROMIUM_PATH') or shutil.which('chromium'),args=['--no-sandbox'])
 page=b.new_page(viewport={'width':900,'height':900}); errors=[]; page.on('pageerror',lambda e:errors.append(str(e)))
 page.set_content(html); assert page.get_by_text('Words today').count()==1; assert page.get_by_text('Period totals').count()==1
 page.evaluate("window.actions=[];window.webkit={messageHandlers:{analyticsAction:{postMessage:x=>actions.push(x)}}}")
 page.keyboard.press('2');assert page.locator('.calendar .day').count()==30
 page.keyboard.press('h');assert page.get_by_text('Selected day · 2026-11-28').count()==1
 page.keyboard.press('3');assert page.locator('.heat button').count()==365
 page.keyboard.press('BracketLeft');assert page.locator('.heat button').count()==365
 page.keyboard.press('Home');assert page.get_by_text('Selected day · 2026-11-29').count()==1
 page.keyboard.press('Control+g');page.keyboard.press('r');page.keyboard.press('F10');assert page.evaluate('actions')==['THEME','REFRESH','CLOSE']
 page.evaluate("window.updateAnalytics({theme:{...data.theme,name:'Light',bg:'#ffffff',panel:'#eeeeee',text:'#222222'}})");assert 'Light' in page.locator('#subtitle').inner_text();assert page.locator('.heat button').count()==365
 page.keyboard.press('1')
 assert page.locator('tbody tr').first.locator('td').all_inner_texts()[:5]==['Today','123','2','700','10']
 page.evaluate("""window.updateAnalytics({...data,daily:{'2026-11-29':{words_added:130,words_deleted:3,characters_added:740,characters_deleted:15}},periods:data.periods.map(p=>({...p,totals:{words_added:130,words_deleted:3,characters_added:740,characters_deleted:15},average:130})),goals:[{written:130,target:500,remaining:370,percent:26},null]})""")
 assert page.locator('tbody tr').first.locator('td').all_inner_texts()[:5]==['Today','130','3','740','15']
 assert page.get_by_text('130 / 500 words · 26%',exact=True).count()==1
 page.keyboard.press('2')
 assert page.locator('.calendar .day[aria-label="2026-11-29, 130 words added"]').count()==1
 page.keyboard.press('1');page.evaluate("window.updateAnalytics({...data,error:'corrupt state'})");assert page.get_by_text('corrupt state').count()==1
 assert not errors,errors
 b.close()
print('Graphical analytics browser smoke test passed')
