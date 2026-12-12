# Sleepy v1.1.0 Liquid Glass 渲染体系侦察报告(只读)

## 0. 基线与仓库状态(先行核验)
- 基线 commit `b356e2349` = "release: Sleepy v1.1.0 (#534)",与 `github/main` 一致(`git rev-parse HEAD github/main` 输出 b356e2349f2f…)。**工作树 checkout 的 HEAD 是 7eacabfde(v1.0.69 文档刷新),是 b356e2349 的祖先**(`git merge-base --is-ancestor HEAD b356e2349` exit 0,`git log b356e2349..HEAD` 为空)。即工作树落后基线 194 文件。
- 玻璃域内 HEAD 与基线有差异的文件共 11 个(`git diff --name-only HEAD b356e2349 -- libraries app/.../ui/component`):ColorPickerDialog、ConflictCard、CourseTableView、FloatDragGeometry、FloatOccurrence、IntRangeSlider、SettingsCards、SettingsLayout、GlassGestureOwnership、GlassSlider、libraries 的 GlassControlMotion.kt。**这些文件本报告一律用 `git show b356e2349:<path>` 读基线内容,行号为基线 blob 行号**;其余引用文件两版逐字节相同(diff 名单不含),行号即工作树行号。WeekGridWidgetProvider.kt 的基线差异仅为 widget appearance 配色管线(diff 已核),竖排文字契约两版相同。
- 工作树干净,仅一个未跟踪 docs 目录(`git status --short`)。本次侦察零写入、零 push、零安装。sleepy worktree 由另一会话(35956c1b)认领,资源闸只拦写类命令,纯读合规。
- `/Users/lingion_k/Glasmio` 存在(ls 确认),Apache-2.0(LICENSE:2),独立 iOS 27 Liquid Glass 框架仓(README.md:5)。主仓通过 Maven 依赖 `io.github.neoruaa.glasmio:glasmio-ui:0.1.4`(app/build.gradle.kts:275)。
- 主仓自有玻璃栈三层:① `libraries/liquid-glass/runtime`(35 个 kt,FLClash 1:1 AGSL 移植,GPL-3.0,agsl 头注 1-4 行);② `third-party/kyant-backdrop`(Kyant0/AndroidLiquidGlass 2.0.0,app/build.gradle.kts:270-271)+ `io.github.kyant0:shapes:1.2.1`(:273);③ Glasmio chrome 桥(app/.../liquidglass/GlasmioChromeBridge.kt)。

## 1. 玻璃实现机制
**管线**:AGSL `RuntimeShader` → `RenderEffect.createRuntimeShaderEffect(shader,"uTexture")`,API 33+ 生效(LiquidGlassEffect.kt:174-205;门槛 third-party/kyant-backdrop/.../androidMain/Platform.kt:10 `SDK_INT >= TIRAMISU`)。背景由 GraphicsLayer.record 录制成纹理(GlassLayerRecorder.kt:14-22),经 kyant `drawPlainBackdrop/layerBackdrop` 喂给 shader child。

**着色器本体**:`libraries/liquid-glass/runtime/src/androidMain/assets/shaders/liquid_glass.agsl`,1233 行,FLClash `liquid_glass.frag`(574 行)逐行 1:1 AGSL 移植(头注:1-35)。uniform 按名绑定,装配表 LiquidGlassShader.kt:111-177(SIZES),build():254-531;精确轮廓打包 144 float/条(LiquidGlassExactContour.kt:19)。

**关键常量(agsl:179-207)**:kLuma=(0.2126,0.7152,0.0722);kFrostTaps=64;kGoldenAngle=2.39996322973;kFrostReach=2.07846096908(=1.2×(σ−0.5)√3);暗线宽 kLine=0.67dp、通道扣减上限 kLineCap=0.298;超椭圆-圆角最大内缩 kCornerGap=0.03;端部压暗深度 kEndShade=3.0dp;色散作用域 kPartReach=10dp/kPartHold=7dp;高光尾长 kRimTail=4.5dp;kSteadyFrost=8dp。

**模糊**:非分离高斯,是 Vogel 黄金角圆盘采样,16/32/64 taps 按 σ≤2/≤3.5/其余 分档(agsl:230-306);reach=max(σ−0.5,0)×kFrostReach;HWUI radius→σ 换算 0.57735r+0.5(agsl:288);已含模糊扣减 σ'=√(σ²−held²)(agsl:291,Effect.kt:64)。默认 blur=2.5dp、bevel=20dp、refraction=60dp、saturation=1.5(LiquidGlassStyle.kt:147-155)。

**折射**:SDF inset+normal;负 refraction=凸透镜,沿法线向外 smoothstep 位移(agsl:919-925);正折射圆截面 depth=min(refraction, limit×halfMinor)×(1−√(1−rise²))(agsl:930),可校准幂 uRefractionProfilePower(933-936)、二次内肩 uRefractionShoulder(937-944)、横向增益 panelLateralShift(864-866,946-948)。

**色散**:红/蓝沿 normal.yx 分离 3 采样,part=normal.yx×0.5×dispersion×(0.6+0.4|ny|…)×(1−smoothstep(7,10,inset))(agsl:971-991);Slider 用窄二次剖面(984-986)。

**边缘雾化**:frost=blur+rimBlur×rise²(951);窄轮廓带 edgeFrost(952-956);frostBand 局部替换(957-963)。

**haze 双图谱**:一张纹理装 clear+高斯预模糊两个不相交槽位,padding=ceil(max(短边×0.5, 剩余blur×3))(LiquidGlassShader.kt:93),SRC_OVER 合槽(Effect.kt:245-283),槽内裁剪 shader HAZE_ATLAS_SHADER(Shader.kt:52-64)。

**高光/暗线/染色/按压光**:方向性 shine 表(8 转角 uShine* uniform,agsl:1192-1218),顶底 facing=ny² 与 ny^16 混合(1093-1103);0.67dp 暗线按像素覆盖率混入(1175-1183);tint 覆盖率 + clash 可读性(5 点 sampleBehind 取背景 luma,1065-1082);按压径向光 exp(−d²/reach²)(1185-1188);解析半 dp 描边(1220-1231)。**无噪点/grain**(全文件无 hash/rand/noise 函数,唯一命中是注释 784 行)。

**圆角**:连续圆角超椭圆,LiquidGlassSuperellipse.kt(945 行)逐行移植 Flutter impeller `round_superellipse_param.cc`(:25),查表常数 :82-135(kGapFactor=0.29289321881=1−cos(π/4),n=2..10 11 档+Bezier 14 档);FlClashGlassShape(radiusDp)(FlClashGlassShape.kt:10-14);正圆胶囊走精确圆弧 SDF(uCircularCorners,Effect.kt:230-241)。

## 2. 材质工厂规格表(LiquidGlassStyle.kt)
| 工厂 | 行 | 关键参数(dp/无量纲) |
|---|---|---|
| regular 浅 | 414-425 | tint 0x8AFDFDFD, contrast .4, sat 2.08, rim .28, rimWidth 1.2, rimTail .17, rimFocus 1, rimAdded .38, hairline .25/.75 |
| regular 深 | 402-412 | tint surfaceContainerHighest α.62, contrast −.4, sat 2.84 |
| pill(Dock 背板) | 433-456 | blur 0, haze .72, hazeBlur 15.6, refractionLimit 1.5;浅 tint 0x93F4F4F4 sat 2.1 hairline .35;深 α.48 sat 1.925 rim .35 |
| menu | 464-481 | blur 12;浅 0xFFF2F2F2 α.743 sat 1.67 bright 1.07;深 0xFF313131 α.747 sat 2.16 bright .82 |
| alert | 484-493 | blur 16, bright .915/.281, sat 1.69/1.67, lateralGain .45 |
| sheet | 500-511 | blur 12;浅 α.70 bright .88 sat 1.90 contrast .05;深 α.59 bright .315 sat 2.50 contrast −.09 |
| tinted | 513-524 | tint α.82, sat 1.2, rim .2/.14, hairlineSide .5/.73 |
| lens(镜片) | 526-540 | refraction −4.3, bevel 5.5, dispersion 6.5, rimBlur 1.5, hairline .42, endShade .045, rimWidth 1.1, 深 bright 1.33 |
| lensContent | 593-604 | refraction 14, bevel 11.2, dispersion 3.6, rimBlur 2.5 |
| sliderLens | 554-576 | refraction 7.8, shoulder 7.5, tint 0x21C5C5C3, frostBand(1.5,7,.5,1.1), dispersion 5, profile 6.5 |
| rim: sheet/alert/menu | 653-668 | sheet shine .24 min .10;alert 深 .75/.1/.03 shine .22,浅 .35/.22/.12/.16;menu 深 .27/.1/.02/.22,浅 .25/.15/.09/.16 |
| standard 降级 | 610-618 | haze>0 → blur=hazeBlur,清 haze/dispersion |
| controlLensShadow | 589-591 | radius 5dp, offset(0,8dp), 黑 α.055×(深?3:1)×lift |

DockToneResponse 校准系数(bright .55/.45/1.0575,dark 14.0392/255/.821569,Style.kt:81-84)**在生产未启用**:全仓无工厂构造它(grep 仅 Style.kt 自身与测试),生产 Dock 用 pill()(LiquidGlassNavigationBar.kt:577)。HCT shiftTone 用 studio.lunabee material-color-utilities(Style.kt:693-697)。

## 3. 控件玻璃变体与几何契约(dp)
- **Dock**(LiquidGlassNavigationBar.kt):BAR_HEIGHT 62、BAR_PADDING 4、EDGE_MARGIN 21、SHADOW_ROOM 8、HIT_SLOP 8、MAX_ITEM_EXTENT 86、MIN_LENS_WIDTH 94、FULL_WIDTH_COUNT 5、ICON_SIZE 28、LABEL_SIZE 10(最小 9)、LABEL_LEADING 14.5、JELLY_SPEED 2.4/STRETCH .24/BRAKE 25/SQUASH .16/ASPECT 1.35、GLOW reach 28/growth 3/peak .06/wash .7(LiquidGlassPhysics.kt:374-404)。背板胶囊 radius=h/2,底 surfaceContainer α.72(深)/.88(浅)+1dp 边框(白 .12/黑 0x1F)+12dp 阴影(NavigationBar:554-570);材质 pill(:577)+浮起 lens(:759)+字形 lensContent(:900);明暗滞回 enterLight=223.5/255、enterDark=153.5/255(:170,BackdropAppearanceHysteresis.kt:8-27);lens 描边 1.1dp+0.67dp(:842,851)。默认路由 PillNavigationBar.kt:146-147;Glasmio 版 Dock 走 SleepyGlasmioDockHost(GlasmioChromeBridge.kt:153,SleepyNavHost.kt 调用),门槛 API31+ 且 LiquidGlass(:93-94)。
- **Toggle**(GlassSwitch.kt):外框 68×48,轨道 63×28 胶囊,thumb 37+21·lift × 24+(43/3)·lift(:150-151),行程 22dp(:69),焦点框 2dp(:167),材质 controlLens(:159)。
- **Slider**:thumb 37×24,range ×.75,轨高 8,tick 直径 2/偏移 14,触高 48,LIFT_SCALE 1.55(SliderVisuals.kt:39-46);禁用整条 α.38(基线 GlassSlider.kt:272);range 幽灵轨 16dp、把手 4×44dp(基线:179-188);拖拽 slop 10dp(:69)。
- **按钮**(GlassButtons.kt):触标 48、光碟 36、净空 6、间距 8、密集 4(:62-66);最小体高 33.5、内距 12/6(:75-79);默认体 CircleShape(:102)。
- **弹窗/菜单载体**(GlassOverlays.kt):alert FlClashGlassShape(34)(:139)、menu 32(:233)、date 34(:304);按压整板 scale 1.0125,spring damping .565/stiffness 256(:146-149);下拉菜单宽 112–280、边距 16、纵内距 10(GlassPopupMenu.kt:121-171)。
- **设置分组卡**(基线 SettingsCards.kt:123,241):玻璃 FlClashGlassShape(26),经典 SleepyTheme.shapes.large;行高 ≥52/68(带描述)(基线 SettingsLayout.kt:72,469);间距阶 xxs4/xs8/sm12/md16/lg24/xl32(Theme.kt:408-415)。

## 4. 降级路径与主题切换
- 主题开关:UiStyle Classic/LiquidGlass(UiStyle.kt:6-13),持久化 KEY_UI_STYLE 回退 KEY_DOCK_THEME(AppPrefs.kt:426-429);GlassHost(enabled=uiStyle==LiquidGlass)(Theme.kt:626),ripple 仅经典(:599);controlFill 仅真有 GlassHost 时透明(GlassControlModifier.kt:293-295)。
- API<33:standard() 坍缩材质后 blur(剩余 √(r²−held²))+vibrancy(饱和度 1.5 颜色矩阵)(Effect.kt:59-74;kyant Blur.kt:9-24、ColorFilter.kt:41-44)+纯色 tint drawRect(GlassControlModifier.kt:278)+CPU 渐变发丝描边 0.5dp(:249-272)。
- API<31:RenderEffect 整体不可用(Platform.kt:7),blur 空操作,只剩 tint+描边;Dock 背板退化为半透明色块+边框+阴影(NavigationBar:561-571 gate S)。
- shader 编译/装配抛错:catch Throwable 回退同上(Effect.kt:206-226);Dock lens shader 创建 runCatching 失败置 null(DockLensShader.kt:16-18),绘制走无 shader 分支(NavigationBar:801)。
- 弹窗:overlayGlass() 假 → 原生 MaterialAlertDialog(GlassOverlays.kt:126-137)。

## 5. WeekGrid 竖排文字契约(基线 WeekGridWidgetProvider.kt,行号为 b356e2349 blob)
- 外框几何:outerPad 6×2、headH 56、bodyH 地板 20、节隙 1.5×(n+1)、slotH 地板 3、餐带 24×fontScale(:168-180);slotH<9dp 切纯色带档(:192-193);容器圆角 18dp(:308)。
- 课程卡:圆角 10dp、描边 0.5dp α80;填充 α colorless 153/255、灰日 120、常规 200(:742-753);文字色 isDarkOn(0.299/0.587/0.114 luma<0.55)→白,否则 0xFF1D1B20(:759,1029)。
- 字号预算:unifiedPad 4dp、下限 11dp、上限 min(headH×0.24,13dp) 且 ≤列可用宽×0.92(:682-687);room 预留=min(11dp×0.7, 卡可用高×0.35)(:701,774);**真实可用高 nameAvailH=卡高−2×pad−room 预留,不夹下限**(:702,775);每卡 ideal=nameAvailH/unitH 夹 [11dp,ceil],全表取最小统一(:706-710)。
- token 化(:968-1000):CJK 连段直立;Latin ≥2 整组旋转 90° 不可拆;单 Latin 直立;标点旋转或 Vertical Forms 替换(U+FE19–FE44 映射表 :934-953);单位高 CJK=1/字、Latin=measureText@size1(:1011-1025)。
- 截断:CJK/标点逐字贪心,Latin 整组放不下即断(:789,807-810);省略号占 1 字高、尾部逐字回退(:827);**极矮卡兜底:首字缩到 nameAvailH(夹 [1px,charSize])**(:834-840)。
- 绘制:CJK 基线 cy+size×0.82;Latin/标点 translate+rotate(90f) 基线 size×0.35(:851-874)。教室角标 0.62× 字号夹 [5,8]dp、α160、按宽 0.55em/字截断(:887-903),钳制函数 weekGridRoomLabelLayout(:201)。

## 6. 课程卡几何(基线 CourseTableView.kt)
圆角 12·scale·cornerRatio(:1739);外距 2dp 内距 4dp(:1761,1767);**dragDim=0.38**(Theme.kt:400)仅施于被拖起源占位卡,跟手浮卡恒全亮(:1715-1716,1763);浮卡阴影 6·scale dp(基线 FloatOccurrence.kt:493),起手阈值 2×touchSlop(:413);周视图巷卡圆角 12·effScale(:2491),天卡 16(:2223,2274),两栏卡最小高 132(:2072)。

## 7. egui/eframe+wgpu 复刻可行性分级(凭知识,全部标注待验证)
**A 级·可精确(纯 CPU 数学/契约,直译 Rust)**:超椭圆路径构建器(查表常数逐搬,tessellate 成 mesh);全部弹簧/jelly 物理常数;全部 dp 几何契约;tokenize/统一字号/截断/极矮卡算法;滞回、dragDim、主题切换;HCT tone 移位(Rust 有 material-color-utilities 类 crate,待验证)。竖排 CJK 逐字堆叠可精确;**Latin 整组旋转 egui 无原生文字旋转,需按字形 mesh 自行变换**(galley 取 glyph rect 后自建 mesh,待验证)。
**B 级·可 1:1 数学但需近似落地(单 WGSL fragment pass)**:agsl main 全链(SDF inset/normal、折射位移、色散 3 采样、Vogel 16/32/64 盘、rim/shine/tint/glow、解析描边)都是对一张 backdrop 纹理的纯采样数学,可整体译 WGSL;WGSL 允许动态数组索引,比 AGSL 限制更松。近似来源:AGSL half4 精度 vs WGSL f32/f16、Skia eval 局部 px vs WGSL 归一化 uv、光栅化 AA 覆盖率差异(0.67dp 发丝线最敏感)。HWUI radius→σ 公式须原样保留。
**C 级·必须自定义 wgpu pass(egui Painter 本身给不了)**:① backdrop 捕获——egui 无保留场景纹理,需把玻璃下方内容先画进 offscreen RT,再玻璃 pass 采样,再画前景(egui_wgpu PaintCallback/CallbackTrait prepare+paint,版本 API 待验证);② haze 双图谱的高斯预模糊(分离高斯 render/compute pass 写第二槽位,padding/剩余 σ 契约照搬);③ 多 pane 图谱打包与 uClamp 槽位;④ Dock 字形 lensContent(文字层单独 RT 供透镜采样);⑤ CPU 平均 luma 读回(异步 readback 或 compute 归约;shader 内 5 点 tap 可免读回)。嵌套弹窗的 overlayBackdrop 场景图契约(GlassHost scenes)要在立即模式里显式重排层序,是最大结构工程。
**性能**:64 taps×3(色散)/像素/pane,桌面 GPU 常规尺寸无虞;全屏 backdrop RT 每帧重绘是主开销。**噪点不存在,无需复刻**。

## 8. 待用户裁决(有歧义必问,先问后做)
1. 生产未启用的 DockToneResponse/brightRim/darkLowTone 等着色器候选分支,"1:1 全功能"是否包含?(建议只移植生产路径,候选分支列为台账后续项)
2. Glasmio 0.1.4 二进制依赖的 Dock/TopBar 路径是否纳入首期?(本地 Glasmio 仓源码与已发布 0.1.4 是否同版未核验)
3. 像素级验收标准:安卓 GPU 渲染测试无法在桌面复跑,桌面端金像基线以什么为准(数学单测+人工目测,还是自建截屏对比)?

## KEY FACTS
- 基线 b356e2349=v1.1.0=github/main;工作树 HEAD 7eacabfde 是其祖先(落后 194 文件),11 个玻璃域差异文件已改用 git show 基线 blob 读取,行号按基线标注(git merge-base --is-ancestor exit 0;git diff --name-only 名单)
- 玻璃主栈=FLClash GPL-3.0 frag 的 1:1 AGSL 移植:libraries/liquid-glass/runtime/src/androidMain/assets/shaders/liquid_glass.agsl 1233 行(头注 1-4),API33+ RuntimeShader+RenderEffect(LiquidGlassEffect.kt:174-205,kyant Platform.kt:10)
- 模糊=Vogel 黄金角圆盘 16/32/64 taps 按 σ≤2/≤3.5/其余分档(agsl:230-306),kFrostReach=2.07846096908,kGoldenAngle=2.39996322973;默认 blur 2.5dp/bevel 20dp/refraction 60dp/sat 1.5(LiquidGlassStyle.kt:147-155)
- 关键常量:暗线 kLine=0.67dp/kLineCap=0.298、色散域 kPartReach=10/kPartHold=7、高光尾 kRimTail=4.5、端暗 kEndShade=3.0、kCornerGap=0.03(agsl:179-207);无噪点函数(全文件 grep 仅注释命中)
- 圆角=Flutter impeller round_superellipse_param.cc 逐行移植(LiquidGlassSuperellipse.kt:25,常数 82-135,kGapFactor=0.29289321881);正圆胶囊走精确圆弧 SDF(Effect.kt:230-241)
- 材质工厂全表在 LiquidGlassStyle.kt:400-618(regular/pill/menu/alert/sheet/tinted/lens/lensContent/sliderLens+rim 工厂+standard 降级);pill haze .72/hazeBlur 15.6/menu blur 12/alert blur 16/lens refraction −4.3 dispersion 6.5
- Dock 几何:LiquidGlassPhysics.kt:374-404(BAR_HEIGHT 62/PADDING 4/EDGE_MARGIN 21/MAX_ITEM_EXTENT 86/ICON 28/JELLY_*/GLOW 28/.06/.7);明暗滞回 223.5/255 与 153.5/255(LiquidGlassNavigationBar.kt:170);生产用 pill+lens+lensContent(:577,759,900),DockToneResponse 生产未启用(grep 全仓无构造点)
- 控件几何:Toggle 68×48/轨 63×28/thumb 37×24+lift 变形(GlassSwitch.kt:150-173);Slider thumb 37×24/轨 8/触高 48/LIFT 1.55(SliderVisuals.kt:39-46);按钮触标 48/碟 36/体高 33.5(GlassButtons.kt:62-79);弹窗载体圆角 alert34/menu32/date34(GlassOverlays.kt:139,233,304);设置卡 26(基线 SettingsCards.kt:123)
- 降级三级:API<33→standard()+高斯 blur+vibrancy(sat1.5)+纯色 tint+CPU 0.5dp 描边(Effect.kt:59-74,GlassControlModifier.kt:249-278);API<31→仅 tint+描边,Dock 退半透明色块 α.72/.88+1dp 边框(NavigationBar:561-571);shader 抛错同回退(Effect.kt:206-226);主题开关 UiStyle(Classic/LiquidGlass,UiStyle.kt:6-13,AppPrefs.kt:426-429,Theme.kt:626)
- WeekGrid 竖排契约(基线 WeekGridWidgetProvider.kt):真实可用高不夹下限(:702,775),统一字号=全表最小 ideal 夹[11dp,min(headH×.24,13dp)](:682-710),CJK 逐字/Latin≥2 整组旋转 90° 不拆(:789,807-810),极矮卡首字缩到 nameAvailH(:834-840),卡圆角 10dp/描边 0.5dp(:745-753),slotH<9dp 切色带(:192-193)
- 课程卡:圆角 12·scale·cornerRatio(基线 CourseTableView.kt:1739),外距 2/内距 4dp(:1761,1767),dragDim=0.38 仅占位卡(Theme.kt:400,:1763),浮卡阴影 6·scale dp(基线 FloatOccurrence.kt:493)
- Glasmio 仓存在(/Users/lingion_k/Glasmio,Apache-2.0),主仓依赖 glasmio-ui:0.1.4(app/build.gradle.kts:275),Dock/TopBar 桥门槛 API31+LiquidGlass(GlasmioChromeBridge.kt:93-94);kyant-backdrop 2.0.0 为仓内 third-party 源码(app/build.gradle.kts:270-271)
- egui 分级:A 精确=超椭圆/物理/几何/tokenize/截断/滞回;B 近似=AGSL→WGSL 单 pass 全光学链(精度/采样语义差);C 自定义 wgpu=backdrop 捕获 RT、haze 高斯预模糊双图谱、多 pane 打包、字形透镜、luma 读回(egui_wgpu PaintCallback,API 版本待验证)

## RISKS
- 工作树落后基线:后续移植台账引用行号必须区分「工作树行号」与「b356e2349 blob 行号」,11 个差异文件若照工作树抄会拿到 v1.0.69 旧契约;开工前须按分支基线铁律从 github/main 切新 worktree(sleepy 现 worktree 被会话 35956c1b 独占,禁串区)
- 许可传染:AGSL 与 runtime 是 FLClash GPL-3.0 衍生物(agsl:4),sleepy-desktop 若 1:1 移植则整仓 GPL-3.0;Glasmio 为 Apache-2.0 需分仓/分层隔离;kyant-backdrop 许可本次未核验,移植前必读其 LICENSE
- egui/eframe/wgpu 能力断言全部凭知识未对 crate 实测:PaintCallback/CallbackTrait 签名、自定义 mesh UV/纹理绑定、文字旋转缺失、f16 支持随版本漂移,设计文档落地前须以选定版本源码验证(建议锁 egui 版本并写 spike)
- 像素级 1:1 在桌面不可证:AGSL half4 精度、Skia eval 像素坐标语义、Skia AA 覆盖率与 wgpu 光栅化有系统性差异,0.67dp 发丝线与超椭圆边缘最敏感;安卓 androidTest GPU 回归无法复跑,需自建桌面金像/数学单测双轨验收,标准待用户裁决
- backdrop 场景图是最大结构工程:GlassHost 嵌套弹窗 overlayBackdrop、多 pane 图谱打包、haze 双槽、Dock 字形独立透镜层,在 egui 立即模式里要显式重排 RT 层序;漏一层就是整块玻璃采样错背景
- DockToneResponse/brightRim/darkLowTone 等着色器分支生产未启用(grep 无构造点),「1:1 全功能」范围含不含休眠候选路径需用户裁决,否则台账工作量估计失真
- Glasmio 本地仓源码与 Maven 已发布 0.1.4 是否同版未核验(gradle.properties 无 version 命中),照本地源码复刻 GlasmioNavigationBar 行为可能与线上二进制有漂移;需按 tag/release 对版
- 竖排文字字号/截断依赖 Android Paint.measureText 度量;egui 字体光栅化度量不同,同字体同算法也会漂移,统一字号与截断点须以「同字体+度量模型对齐」为前提,否则 WeekGrid 契约测试在桌面失真
- 每帧全屏 backdrop RT+64taps×3 色散的开销在低端核显/软渲染(wgpu 兼容层)未测;Windows 上 wgpu 后端(DX12/Vulkan/GL)差异可能触发 shader 编译回退,桌面端也需复刻降级阶梯而非只有满血路径
