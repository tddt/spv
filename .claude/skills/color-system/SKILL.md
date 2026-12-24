---
name: color-system
description: 生成和校验 UI 色板。用于配色、主题色、潘通色、按年龄与性格适配色彩、深浅模式。
---

## 步骤
1. 写情绪句和 3 个关键词（例：清醒、轻盈、可信）。
2. 读同目录 audience-palettes.md，按“年龄定可读性与节奏，性格定色相与饱和度”组合。
3. 需要潘通时读 pantone-reference.md。
4. 生成角色色：bg、surface、text、text-muted、primary、on-primary、accent、success、warning、danger、border。
5. 中性色带一点主色色相，避免死灰和纯黑纯白的生硬对撞。
6. 深色模式单独调：降低大面积饱和度，用明度分层，不做简单反色。
7. 用 `python3 check_contrast.py 前景 背景` 校验每组文字配色，不达标就调明度，尽量保住色相。

4 步之外：先在 signature-themes.md（首选）或 themes.md（备用）找最接近的主题作起点，再按产品意象改色，不要原样套用；用法见 color-usage.md。

## 让配色“有灵魂”
- 从具体意象取色（清晨泳池、旧书页、雨后苔藓），而不是从色轮凑数。
- 主色负责身份，点缀色负责惊喜，只出现在少数关键时刻。
- 交换测试：把这套色换到别的产品上也完全成立，说明还不够专属。

## 输出格式
情绪句；色板表（角色 / HEX / 潘通参考或“无” / 用途）；CSS 变量；对比度结果；适合与不适合的人群。
