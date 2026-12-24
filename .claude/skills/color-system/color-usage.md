# 色彩使用规范

## 三层 token
1. 原始层：色阶（primary-50…950、neutral-*）。组件禁止直接引用。
2. 语义层：bg / surface / text / primary / danger 等。组件默认用这层。
3. 组件层：仅在需要例外时建立，如 button-primary-bg。

## 面积与层级
- 中性 70、主色 20、点缀 10 是起点；数据后台可到 90/8/2，营销页可让主色超过 50%。
- 一屏只有一个主按钮使用实心主色。
- 浅色靠边框与淡阴影分层；深色靠 surface 明度分层，阴影基本失效。

## 交互状态
| 状态 | 处理 |
|---|---|
| hover / pressed | primary-hover / primary-pressed |
| selected | primary-subtle 底加勾选、指示条或字重 |
| focus | 2px focus-ring，外偏移 2px |
| disabled | surface 底加 text-muted，并说明原因 |
| error | danger 描边加图标加文字 |

## 渐变
只在有叙事意义处使用；色相差不超过 60°，在 oklch 空间插值：
`linear-gradient(in oklch 135deg, A, B)`。渐变上的文字按最不利的一端测对比度。

## 图表色
分类色（浅色底，按序取用，最多 6 类）：#2F6DB5 #D9822B #2E8B6E #B8508A #7A62C4 #8A7A2E
顺序数据用单一色相由浅到深；正负数据用双向色阶，中点为中性色。
必须加直接标注、形状或线型，不能只靠颜色；浅底上的细线和小字先测对比度。

## 组合公式
主题 = 行业定基调 → 年龄定明度对比与字号 → 性格定彩度与点缀 → 场景（时间、光线、时长）定深浅模式。
给用户 3 套时，色相或气质必须明显不同，不能只是深浅变化。
