> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/5-publish/get-listed.md)。如与英文版有出入，以英文版为准。

# 申请上架

本页内容已并入[发布插件](../publishing.md)。

## 你的上架条目会是什么样子

决定这一点的是两个文件，而且都是你已经和 `plugin.toml` 放在一起的
文件。清单文件里的任何地方都没有写出它们的名字 —— 打包工具是靠文件名
本身把它们拾取出来的，注册表则从它刚刚验证过的包里把它们读回来。你
从来不需要输入任何 URL，任何人也无法替你输入。

**图标** —— 你插件卡片上显示的图片。以下任意一种：

<!-- doctest: illustrative reason="the accepted filenames, not a command; spec/icon-formats.yaml is the list both the packer and the registry read" -->
```
icon.png    icon.webp    icon.svg    icon.jpg    icon.ico
```

`astra-plugin new` 会生成一个占位用的 `icon.svg` 脚手架，让你有东西
可以替换。请把它画成正方形；它显示时大约只有 64 像素，所以需要的是
一个鲜明的轮廓，而不是精细的细节，而且因为商店会跟随用户的主题，图标
在浅色和深色背景下都应该能看清。带透明背景的 PNG 是常见的答案。

如果你使用 SVG，请保持它是静态的：不要有 `<script>`，不要有 `on*`
事件处理器，不要有 `<foreignObject>`，也不要引用你机器之外的任何东西。
带有这些内容的图标会被丢弃，你的插件会以没有图片的方式上架。这不会
让你的发布失败 —— 一个装饰性文件不应该成为软件发布的关卡 —— 但你会
收到相应的警告，而且没有人能看到你的图标。

**请把它控制在 8 KiB（8,192 字节）以内。** 每个上架插件的图标都会被内嵌进
同一份签名目录，而每一个 Astra 安装都会完整下载这份目录，所以一个大图标的
代价由每个插件的每个用户来付。更大的图标同样会被丢弃 —— 你的发布照常上架，
但卡片上显示的是一个字母而不是你的图片 —— `astra-plugin build` 会在你打标签
之前提醒你。请按 128×128 导出：用质量 80 的 WebP，即使是细节丰富的图也只有
几 KB，而扁平设计做成 SVG 通常更小。

**`README.md`** —— 你插件的详情页，在有人点击卡片时展示。这是一个人在
决定是否安装你的插件时会读的内容，因此它比那一行摘要更有价值。

它会以 GitHub 风味的 markdown 渲染，包括表格。

**Astra 不显示 README 中的任何图片，只显示它的 alt 文本。** 在本该出现
图片的位置，商店会显示方括号中的文字。这段文字就是读者能从你的截图中得到
的全部信息，而 alt 文本为空的图片 `![](docs/editor.png)` 什么也不会显示。
请把 alt 文本写成你希望读者读到的那句话，而不是文件名或“截图”二字：

<!-- doctest: illustrative reason="markdown an author writes in their own README; there is nothing here for a runner to execute" -->
```markdown
![The command editor, mid-roll](docs/editor.png)
![The trigger firing on a natural 20](docs/trigger.png)
```

注册表在推导你的上架条目时会应用三条规则。前两条决定了在这项改动之前
发布的 Astra 版本会显示什么，因为那些版本仍然会显示托管在 GitHub 上的
图片：

- **用相对路径链接图片**，并把它们提交到你的仓库中。它们会被重写为
  指向你发布所构建的那个确切 commit，所以在有人批准了这次上架之后，
  图片不可能再发生变化。
- **托管在 GitHub 之外的任何地方的图片都会被丢弃**，替换为它们的
  alt 文本，包括构建徽章(build badge)在内。这更像是一条隐私规则，而
  不是安全规则：渲染出的 README 中每一张远程图片，都是用户机器在尚未
  安装任何东西之前发出的一次请求。
- **原始 HTML 会被剥除。** 布局请用 markdown 来完成。

过长的 README 会在 16 KB 处、按行边界截断，并附带一个指向 GitHub 上
完整内容的链接。

## 绑定你的仓库

[绑定你的仓库](../publishing.md#绑定你的仓库)。

## 给代理授予访问权限

[给代理授予访问权限](../publishing.md#给代理授予访问权限)。
