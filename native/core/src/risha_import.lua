-- Risha -> Moho importer (reads character.rsm exported by Risha / ريشة)
-- Tool button for the Tools palette. Install once: <Moho Custom Content>/scripts/tool/
-- (this file + rs_risha_import.png), or use Scripts > Install Script...
-- Uses only the documented scripting interface (mohoscripting.com).

ScriptName = "RS_RishaImport"
RS_RishaImport = {}

function RS_RishaImport:Name() return "Risha Import" end
function RS_RishaImport:Version() return "2.1" end
function RS_RishaImport:Description() return "Import a Risha character (character.rsm)" end
function RS_RishaImport:Creator() return "Risha Studio" end
function RS_RishaImport:UILabel() return "Import Risha Character" end
function RS_RishaImport:IsRelevant(moho) return true end
function RS_RishaImport:IsEnabled(moho) return true end
function RS_RishaImport:ColorizeIcon() return false end

local function split(line)
	local t = {}
	for field in (line .. "\t"):gmatch("([^\t]*)\t") do t[#t + 1] = field end
	return t
end

-- كل خطوة محمية: إذا وحدة فشلت نكمل الباقي ونكتب السبب
function RS_RishaImport:Try(step, fn)
	local ok, err = pcall(fn)
	if not ok then
		self.errorCount = self.errorCount + 1
		if #self.errors < 40 then self.errors[#self.errors + 1] = step .. ": " .. tostring(err) end
	end
	return ok
end

-- يقرا الملف لشجرة طبقات بدون ما ينفذ أي شي منه
function RS_RishaImport:Parse(path)
	local f = io.open(path, "r")
	if not f then return nil, "Cannot open the file (use a folder path with English letters only)" end
	local head = split((f:read("*l") or ""):gsub("\r$", ""))
	if head[1] ~= "RISHAMOHO" then
		f:close()
		if (head[1] or ""):sub(1, 2) == "PK" then return nil, "This is a ZIP. Unzip it first, then choose character.rsm" end
		return nil, "Not a Risha file (choose character.rsm)"
	end
	local doc = { layers = {} }
	local stack = {}
	local layer, bone, point
	local n = tonumber
	for line in f:lines() do
		local a = split((line:gsub("\r$", "")))
		local tag = a[1]
		if tag == "DOC" then
			doc.width, doc.height, doc.fps, doc.frames = n(a[2]), n(a[3]), n(a[4]), n(a[5])
		elseif tag == "LAYER" then
			local l = { kind = a[2], name = a[3], visible = a[4] == "1", masking = n(a[5]), groupMask = n(a[6]),
				alpha = {}, bones = {}, points = {}, curves = {}, shapes = {}, layers = {}, switch = {} }
			local parent = stack[#stack]
			if parent then parent.layers[#parent.layers + 1] = l else doc.layers[#doc.layers + 1] = l end
			stack[#stack + 1] = l
			layer = l
		elseif tag == "END" then
			stack[#stack] = nil
			layer = stack[#stack]
		elseif layer then
			if tag == "ALPHA" then layer.alpha[#layer.alpha + 1] = { n(a[2]), n(a[3]) }
			elseif tag == "BONE" then
				bone = { name = a[2], parent = n(a[3]), length = n(a[4]), strength = n(a[5]), hidden = a[6] == "1",
					shy = a[7] == "1", noik = a[8] == "1", pos = {}, angle = {}, scale = {} }
				layer.bones[#layer.bones + 1] = bone
			elseif tag == "BP" then bone.pos[#bone.pos + 1] = { n(a[2]), n(a[3]), n(a[4]) }
			elseif tag == "BA" then bone.angle[#bone.angle + 1] = { n(a[2]), n(a[3]) }
			elseif tag == "BS" then bone.scale[#bone.scale + 1] = { n(a[2]), n(a[3]) }
			elseif tag == "P" then
				point = { x = n(a[2]), y = n(a[3]), bone = n(a[4]), width = n(a[5]), keys = {} }
				layer.points[#layer.points + 1] = point
			elseif tag == "PK" then point.keys[#point.keys + 1] = { n(a[2]), n(a[3]), n(a[4]) }
			elseif tag == "CURVE" then
				local c = { closed = a[2] == "1", ids = {} }
				for i = 3, #a do c.ids[#c.ids + 1] = n(a[i]) end
				layer.curves[#layer.curves + 1] = c
			elseif tag == "SHAPE" then
				layer.shapes[#layer.shapes + 1] = { fill = a[2] == "1", outline = a[3] == "1", curve = n(a[4]), segments = n(a[5]),
					fc = { n(a[6]), n(a[7]), n(a[8]), n(a[9]) }, lc = { n(a[10]), n(a[11]), n(a[12]), n(a[13]) }, width = n(a[14]) }
			elseif tag == "SWITCH" then layer.switch[#layer.switch + 1] = { n(a[2]), a[3] }
			end
		end
	end
	f:close()
	if not doc.width then return nil, "The file is incomplete" end
	return doc
end

local function vec(x, y)
	local v = LM.Vector2:new_local()
	v:Set(x, y)
	return v
end

local function rgb(c)
	local col = LM.rgb_color:new_local()
	col.r = math.floor(c[1] * 255 + 0.5)
	col.g = math.floor(c[2] * 255 + 0.5)
	col.b = math.floor(c[3] * 255 + 0.5)
	col.a = math.floor(c[4] * 255 + 0.5)
	return col
end

-- مفتاح خطي حتى تبقى الحركة مثل ريشة (بدون تنعيم موهو بين المفاتيح)
local function key(channel, frame, value)
	channel:SetValue(frame, value)
	pcall(function() channel:SetKeyInterp(frame, MOHO.INTERP_LINEAR or 0, 0, 0) end)
end

function RS_RishaImport:BuildBones(moho, layer, data)
	local skel = moho:LayerAsBone(layer):Skeleton()
	local made = {}
	for i, b in ipairs(data.bones) do
		self:Try("bone " .. b.name, function()
			local bone = skel:AddBone(0)
			made[i] = bone
			bone:SetName(b.name)
			bone.fParent = b.parent
			bone.fLength = b.length
			if b.strength then bone.fStrength = b.strength end
			bone.fHidden = b.hidden
			for _, k in ipairs(b.pos) do key(bone.fAnimPos, k[1], vec(k[2], k[3])) end
			for _, k in ipairs(b.angle) do key(bone.fAnimAngle, k[1], k[2]) end
			for _, k in ipairs(b.scale) do key(bone.fAnimScale, k[1], k[2]) end
			self.count.bones = self.count.bones + 1
		end)
		-- خصائص إصدارات 10 و12 وما بعدها؛ بالإصدارات الأقدم تنتجاهل بدون خطأ
		if made[i] and b.shy then pcall(function() made[i].fShy = true end) end
		if made[i] and b.noik then pcall(function() made[i].fIgnoredByIK = true end) end
	end
end

-- منحني واحد من قائمة نقاط؛ يرجع أرقام نقاطه بموهو
function RS_RishaImport:AddCurve(mesh, data, ids, closed)
	-- ريشة تعيد أول نقطة بنهاية المنحني المغلق، وأحياناً نقاط متطابقة ورا بعض: موهو يلغيها
	-- وقت اللحام فيخرب الإغلاق، فنشيلها قبل البناء
	local function same(a, b) return math.abs(a.x - b.x) < 0.0001 and math.abs(a.y - b.y) < 0.0001 end
	local list = {}
	for _, id in ipairs(ids) do
		local p = data.points[id + 1]
		if p and not (list[#list] and same(list[#list], p)) then list[#list + 1] = p end
	end
	local looped = #list > 3 and same(list[1], list[#list])
	if looped then list[#list] = nil end
	if #list < 2 then error("curve has fewer than 2 points") end
	-- منحني مفتوح بس أوله = آخره: نتركه يرجع لأوله باللحام
	if looped then closed = true end
	local first = mesh:CountPoints()
	local points = {}
	for i, p in ipairs(list) do
		if i == 1 then mesh:AddLonePoint(vec(p.x, p.y), 0) else mesh:AppendPoint(vec(p.x, p.y), 0) end
		points[i] = { index = first + i - 1, data = p }
	end
	if closed and #list > 2 then
		mesh:AppendPoint(vec(list[1].x, list[1].y), 0)
		mesh:WeldPoints(mesh:CountPoints() - 1, first, 0)
	end
	if mesh:CountPoints() ~= first + #list then
		error("points " .. (mesh:CountPoints() - first) .. " of " .. #list .. " (closed " .. tostring(closed) .. ")")
	end
	for _, q in ipairs(points) do
		local mp = mesh:Point(q.index)
		mp:SetCurvature(0, 0)
		mp.fParent = q.data.bone
		for _, k in ipairs(q.data.keys) do key(mp.fAnimPos, k[1], vec(k[2], k[3])) end
		-- سمك الخط المتغير (ضغط الفرشاة)
		if q.data.width and q.data.width >= 0 then pcall(function() mp.fWidth:SetValue(0, q.data.width) end) end
	end
	return points
end

function RS_RishaImport:BuildMesh(moho, layer, data)
	local mesh = moho:LayerAsVector(layer):Mesh()
	local shapes = {}
	for _, s in ipairs(data.shapes) do shapes[s.curve] = shapes[s.curve] or {}; table.insert(shapes[s.curve], s) end
	for ci, curve in ipairs(data.curves) do
		for si, s in ipairs(shapes[ci - 1] or {}) do
			self:Try("shape " .. data.name .. " #" .. ci .. "." .. si, function()
				-- خط الحدود المفتوح على منحني مغلق: ينرسم بمنحني مفتوح لحاله
				local open = (not s.fill) and s.segments < #curve.ids
				local points = self:AddCurve(mesh, data, curve.ids, curve.closed and not open)
				mesh:SelectNone()
				for _, q in ipairs(points) do mesh:Point(q.index).fSelected = true end
				local before = mesh:CountShapes()
				moho:CreateShape(s.fill, false, 0)
				if mesh:CountShapes() <= before then error("Moho did not create the shape (fill " .. tostring(s.fill) .. ", points " .. #points .. ")") end
				local shape = mesh:Shape(mesh:CountShapes() - 1)
				shape.fHasFill = s.fill
				shape.fHasOutline = s.outline
				shape.fMyStyle.fFillCol:SetValue(0, rgb(s.fc))
				shape.fMyStyle.fLineCol:SetValue(0, rgb(s.lc))
				shape.fMyStyle.fLineWidth = s.width
				self.count.shapes = self.count.shapes + 1
			end)
		end
	end
	mesh:SelectNone()
end

local types = { bone = "LT_BONE", group = "LT_GROUP", switch = "LT_SWITCH", mesh = "LT_VECTOR" }

function RS_RishaImport:Build(moho, data, parent)
	local layer
	if not self:Try("layer " .. data.name, function()
		layer = moho:CreateNewLayer(MOHO[types[data.kind]], false)
		layer:SetName(data.name)
		if parent then moho:PlaceLayerInGroup(layer, parent, true, false) end
		moho:SetSelLayer(layer, false, false)
	end) or not layer then return nil end
	self.count.layers = self.count.layers + 1
	if data.kind == "bone" then self:Try("skeleton " .. data.name, function() self:BuildBones(moho, layer, data) end) end
	if data.kind == "mesh" then self:Try("drawing " .. data.name, function() self:BuildMesh(moho, layer, data) end) end
	if (data.kind == "group" or data.kind == "bone") and data.groupMask and data.groupMask > 0 then
		self:Try("group mask " .. data.name, function() moho:LayerAsGroup(layer):SetGroupMask(data.groupMask) end)
	end
	for _, child in ipairs(data.layers) do self:Build(moho, child, layer) end
	if data.kind == "switch" then
		self:Try("switch " .. data.name, function()
			local values = moho:LayerAsSwitch(layer):SwitchValues()
			for _, k in ipairs(data.switch) do values:SetValue(k[1], k[2]) end
		end)
	end
	if data.masking and data.masking > 0 then self:Try("mask " .. data.name, function() layer:SetMaskingMode(data.masking) end) end
	for _, k in ipairs(data.alpha) do self:Try("alpha " .. data.name, function() key(layer.fAlpha, k[1], k[2]) end) end
	self:Try("visibility " .. data.name, function() layer:SetVisible(data.visible) end)
	return layer
end

function RS_RishaImport:Run(moho)
	local path = LM.GUI.OpenFile("Choose character.rsm")
	if not path or path == "" then return end
	local data, err = self:Parse(path)
	if not data then
		LM.GUI.Alert(LM.GUI.ALERT_WARNING, "Risha Import", err, nil, "OK")
		return
	end
	self.errors, self.errorCount = {}, 0
	self.count = { layers = 0, bones = 0, shapes = 0 }
	self:Try("document", function()
		moho:SetCurFrame(0)
		moho.document:SetShape(data.width, data.height)
		moho.document:SetStartFrame(1)
		moho.document:SetFps(data.fps)
		moho.document:SetEndFrame(data.frames)
	end)
	local root
	for _, l in ipairs(data.layers) do
		-- الطبقة الرئيسية الجديدة تنضاف فوق الرئيسية السابقة، مو داخل آخر مجموعة
		if root then self:Try("select " .. l.name, function() moho:SetSelLayer(root, false, false) end) end
		root = self:Build(moho, l, nil) or root
	end
	self:Try("refresh", function() moho:UpdateUI() end)
	local summary = "Layers " .. self.count.layers .. ", bones " .. self.count.bones .. ", shapes " .. self.count.shapes
	if self.errorCount == 0 then
		LM.GUI.Alert(LM.GUI.ALERT_INFO, "Risha Import: done", summary, "Save the project as .moho", "OK")
		return
	end
	local log = path .. "_log.txt"
	local f = io.open(log, "w")
	if f then f:write(summary, "\nErrors: ", self.errorCount, "\n", table.concat(self.errors, "\n"), "\n"); f:close() end
	for _, e in ipairs(self.errors) do print(e) end
	LM.GUI.Alert(LM.GUI.ALERT_WARNING, "Risha Import: " .. self.errorCount .. " errors", summary, f and ("Send this file: " .. log) or self.errors[1], "OK")
end
