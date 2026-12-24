"""生成 themes.md、themes.css、色卡预览.html。改 THEMES 后重跑即可。"""
import math, pathlib
from check_contrast import ratio

def oklch(L, C, H):
    while True:
        a, b = C*math.cos(math.radians(H)), C*math.sin(math.radians(H))
        l = (L+.3963377774*a+.2158037573*b)**3
        m = (L-.1055613458*a-.0638541728*b)**3
        s = (L-.0894841775*a-1.2914855480*b)**3
        rgb = (4.0767416621*l-3.3077115913*m+.2309699292*s,
               -1.2684380046*l+2.6097574011*m-.3413193965*s,
               -.0041960863*l-.7034186147*m+1.7076147010*s)
        if all(-.0005 <= x <= 1.0005 for x in rgb) or C <= 0: break
        C -= .004
    def g(x):
        x = min(1, max(0, x))
        return 12.92*x if x <= .0031308 else 1.055*x**(1/2.4)-.055
    return '#%02X%02X%02X' % tuple(round(g(x)*255) for x in rgb)

def fit(L, C, H, against, need, step):
    while True:
        c = oklch(L, C, H)
        if all(ratio(c, b) >= need for b in against) or not 0 < L+step < 1: return c
        L += step

# 名称, 意象, 情绪, 适合, 避免, 主色(L,C,H), 点缀(L,C,H), 中性色相, 中性彩度
THEMES = [
 ('晨间泳池','清晨无人的泳池与瓷砖','清醒、轻盈','效率、健康；青年与职场','厚重奢品',(.55,.10,205),(.72,.17,40),210,.008),
 ('雨后苔园','苔藓、湿石、蕨叶','安定、呼吸感','冥想、阅读；内敛型','促销电商',(.48,.09,150),(.75,.12,85),140,.010),
 ('旧书灯下','纸页、黄铜台灯','沉静、有学识','阅读、知识库；中年','儿童产品',(.45,.08,55),(.55,.10,175),75,.014),
 ('深海仪表','夜航仪表与深水','专注、可信','金融、数据；理性型','母婴',(.46,.11,255),(.78,.13,80),250,.012),
 ('杏桃午后','熟杏、亚麻桌布','亲近、柔软','生活记录、社区；感性型','安全与运维',(.58,.13,45),(.55,.09,330),60,.012),
 ('暮色鸢尾','鸢尾花与傍晚天色','想象、浪漫','创作、情感社交；青年','政务',(.50,.15,295),(.76,.13,65),295,.010),
 ('胶片汽水','老胶片与橘子汽水','活泼、外向','社交、活动；外向型','医疗长读',(.57,.19,28),(.80,.12,200),80,.010),
 ('酸橙电台','霓虹招牌与磁带','张扬、冒险','潮流、音乐；青少年与青年','银发产品',(.45,.19,275),(.88,.18,122),275,.010),
 ('积木晴天','积木、蓝天、蜡笔','好奇、快乐','儿童教育','企业后台',(.55,.16,255),(.76,.17,65),85,.015),
 ('松烟墨色','宣纸、松烟、朱印','克制、东方','文化、写作、品牌','低龄娱乐',(.33,.02,250),(.55,.18,32),90,.008),
 ('青瓷','龙泉釉色与水纹','温润、清雅','茶、养生、文博；41 岁以上','电竞',(.52,.07,175),(.55,.12,40),160,.009),
 ('冬日诊室','白墙、薄荷、日光','洁净、让人放心','医疗、保险；全年龄','夜生活',(.48,.09,230),(.66,.11,165),220,.006),
 ('燕麦陶土','陶器、谷物','踏实、疗愈','家居、手作；寻求安定','科技硬件',(.50,.10,38),(.55,.07,120),70,.016),
 ('黑曜金','黑曜石与拉丝金属','高级、含蓄','会员、奢品','老年公益',(.30,.02,285),(.75,.10,85),285,.006),
 ('莓果市集','树莓、无花果','鲜活、自信','美妆、时尚、餐饮','财务报表',(.50,.18,5),(.70,.12,140),20,.008),
 ('极光工坊','极夜与极光','未来、敏锐','开发工具、AI 产品','传统餐饮',(.50,.12,185),(.65,.17,310),240,.012),
]

def theme(t, dark):
    _,_,_,_,_,p,a,nh,nc = t
    n = lambda L, k=1: oklch(L, nc*k, nh)
    bg, surface, raised = (n(.17,1.4), n(.21,1.4), n(.26,1.4)) if dark else (n(.975), n(.995,.4), n(.995,.4))
    bgs = [bg, surface, raised]; d = .01 if dark else -.01
    r = {'bg':bg, 'surface':surface, 'surface-raised':raised}
    r['text'] = fit(.93 if dark else .25, nc, nh, bgs, 7, d)
    r['text-muted'] = fit(.72 if dark else .50, nc*1.5, nh, bgs, 4.5, d)
    r['border'] = n(.33 if dark else .90, 1.5)
    r['border-strong'] = fit(.55 if dark else .66, nc*2, nh, bgs, 3, d)
    r['primary'] = fit(max(p[0],.74) if dark else p[0], p[1], p[2], bgs, 4.5, d)
    on = n(.16) if dark else '#FFFFFF'
    r['on-primary'] = on
    L = .74 if dark else p[0]
    while ratio(oklch(L,p[1],p[2]), bg) < 4.5: L += d
    r['primary-hover'] = oklch(L+(.05 if dark else -.05), p[1], p[2])
    r['primary-pressed'] = oklch(L+(.09 if dark else -.09), p[1], p[2])
    r['primary-subtle'] = oklch(.29 if dark else .945, min(p[1]*.4,.045), p[2])
    r['accent'] = oklch(a[0], a[1], a[2])
    r['on-accent'] = max(['#FFFFFF', '#141414'], key=lambda c: ratio(c, r['accent']))
    for k,H,C in (('success',150,.12),('warning',70,.13),('danger',25,.18),('info',245,.13)):
        r[k] = fit(.78 if dark else .55, C, H, bgs, 4.5, d)
    r['focus-ring'] = r['primary']
    return r

here = pathlib.Path(__file__).parent
md = ['# 16 套情绪主题（原创色值，非潘通色；由 build_themes.py 生成）','',
      '每套含浅色与深色语义 token，以及主色 50–950 色阶。accent 只作装饰和填充，当文字或图标前须另测对比度。']
css, cards, fails = [], [], []
for i,t in enumerate(THEMES, 1):
    name,img,mood,fitfor,avoid,p = t[:6]
    L, D = theme(t, False), theme(t, True)
    md += ['', f'## {i:02d} {name}', f'意象：{img}｜情绪：{mood}', f'适合：{fitfor}｜慎用：{avoid}', '', '| token | 浅色 | 深色 |','|---|---|---|']
    md += [f'| {k} | {L[k]} | {D[k]} |' for k in L]
    scale = [(s, oklch(l, p[1]*c, p[2])) for s,l,c in zip([50,100,200,300,400,500,600,700,800,900,950],
             [.97,.93,.87,.79,.70,.62,.54,.46,.38,.30,.22],[.15,.3,.5,.75,.95,1,1,.9,.75,.6,.45])]
    md += ['', '主色阶：' + ' '.join(f'{s}={c}' for s,c in scale)]
    for mode,r,sel in (('light',L,f'[data-theme="t{i:02d}"]'),('dark',D,f'[data-theme="t{i:02d}"][data-mode="dark"]')):
        css.append(sel+'{'+''.join(f'--color-{k}:{v};' for k,v in r.items())+'}')
        for fg,bg,need in [('text','bg',7),('text-muted','surface',4.5),('primary','bg',4.5),('on-primary','primary',4.5),('on-primary','primary-hover',4.5),('on-primary','primary-pressed',4.5),('text','primary-subtle',4.5),('on-accent','accent',4.5)]:
            if ratio(r[fg], r[bg]) < need: fails.append((name,mode,fg,bg,round(ratio(r[fg],r[bg]),2)))
    def card(r, label):
        return (f'<div style="background:{r["bg"]};color:{r["text"]};padding:16px;border-radius:12px">'
          f'<b>{i:02d} {name}（{label}）</b><p style="color:{r["text-muted"]}">{img}｜{mood}</p>'
          f'<div style="background:{r["surface"]};border:1px solid {r["border"]};padding:12px;border-radius:8px">卡片正文 '
          f'<span style="background:{r["primary"]};color:{r["on-primary"]};padding:6px 12px;border-radius:6px">主按钮</span> '
          f'<span style="background:{r["accent"]};color:{r["on-accent"]};padding:4px 8px;border-radius:99px">点缀</span></div></div>')
    cards += [card(L,'浅'), card(D,'深')]
(here/'themes.md').write_text('\n'.join(md), encoding='utf-8')
(here/'themes.css').write_text('\n'.join(css), encoding='utf-8')
(here/'色卡预览.html').write_text('<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>主题色卡</title><body style="font-family:system-ui;display:grid;grid-template-columns:repeat(auto-fit,minmax(300px,1fr));gap:12px;padding:12px;background:#888">'+''.join(cards), encoding='utf-8')
print('不达标:', fails)
