-- استيراد شخصية من ريشة إلى موهو (ملف character.rsm)
-- Risha -> Moho importer. Uses only the documented scripting interface.

ScriptName = "RS_RishaImport"
RS_RishaImport = {}

function RS_RishaImport:Name() return "Risha Import" end
function RS_RishaImport:Version() return "1.0" end
function RS_RishaImport:Description() return "Import a Risha character (.rsm)" end
function RS_RishaImport:Creator() return "Risha Studio" end
function RS_RishaImport:UILabel() return "استيراد من ريشة (Risha Import)" end
function RS_RishaImport:IsEnabled(moho) return true end

local function split(line)
	local t = {}
	for field in (line .. "\t"):gmatch("([^\t]*)\t") do t[#t + 1] = field end
	return t
end

-- يقرا الملف لشجرة طبقات بدون ما ينفذ أي شي منه
function RS_RishaImport:Parse(path)
	local f = io.open(path, "r")
	if not f then return nil, "Cannot open file" end
	local head = split((f:read("*l") or ""):gsub("\r$", ""))
	if head[1] ~= "RISHAMOHO" then f:close() return nil, "Not a Risha file" end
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
				bone = { name = a[2], parent = n(a[3]), length = n(a[4]), strength = n(a[5]), hidden = a[6] == "1", pos = {}, angle = {}, scale = {} }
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

function RS_RishaImport:BuildBones(moho, layer, data)
	local skel = moho:LayerAsBone(layer):Skeleton()
	for i, b in ipairs(data.bones) do
		local bone = skel:AddBone(0)
		bone:SetName(b.name)
		bone.fParent = b.parent
		bone.fLength = b.length
		if b.strength then bone.fStrength = b.strength end
		bone.fHidden = b.hidden
		for _, k in ipairs(b.pos) do bone.fAnimPos:SetValue(k[1], vec(k[2], k[3])) end
		for _, k in ipairs(b.angle) do bone.fAnimAngle:SetValue(k[1], k[2]) end
		for _, k in ipairs(b.scale) do bone.fAnimScale:SetValue(k[1], k[2]) end
	end
end

-- منحني واحد من قائمة نقاط؛ يرجع أرقام نقاطه بموهو
function RS_RishaImport:AddCurve(mesh, data, ids, closed)
	local points = {}
	for i, id in ipairs(ids) do
		local p = data.points[id + 1]
		if i == 1 then mesh:AddLonePoint(vec(p.x, p.y), 0) else mesh:AppendPoint(vec(p.x, p.y), 0) end
		points[i] = { index = mesh:CountPoints() - 1, data = p }
	end
	if closed and #ids > 2 then
		local p = data.points[ids[1] + 1]
		mesh:AppendPoint(vec(p.x, p.y), 0)
		mesh:WeldPoints(mesh:CountPoints() - 1, points[1].index, 0)
	end
	for _, q in ipairs(points) do
		local mp = mesh:Point(q.index)
		mp:SetCurvature(0, 0)
		mp.fParent = q.data.bone
		for _, k in ipairs(q.data.keys) do mp.fAnimPos:SetValue(k[1], vec(k[2], k[3])) end
	end
	return points
end

function RS_RishaImport:BuildMesh(moho, layer, data)
	local mesh = moho:LayerAsVector(layer):Mesh()
	local shapes = {}
	for _, s in ipairs(data.shapes) do shapes[s.curve] = shapes[s.curve] or {}; table.insert(shapes[s.curve], s) end
	for ci, curve in ipairs(data.curves) do
		for _, s in ipairs(shapes[ci - 1] or {}) do
			-- خط الحدود المفتوح على منحني مغلق: ينرسم بمنحني مفتوح لحاله
			local open = (not s.fill) and s.segments < #curve.ids
			local points = self:AddCurve(mesh, data, curve.ids, curve.closed and not open)
			mesh:SelectNone()
			for _, q in ipairs(points) do mesh:Point(q.index).fSelected = true end
			moho:CreateShape(s.fill)
			if mesh:CountShapes() > 0 then
				local shape = mesh:Shape(mesh:CountShapes() - 1)
				shape.fHasFill = s.fill
				shape.fHasOutline = s.outline
				shape.fMyStyle.fFillCol:SetValue(0, rgb(s.fc))
				shape.fMyStyle.fLineCol:SetValue(0, rgb(s.lc))
				shape.fMyStyle.fLineWidth = s.width
			end
		end
	end
	mesh:SelectNone()
end

local types = { bone = "LT_BONE", group = "LT_GROUP", switch = "LT_SWITCH", mesh = "LT_VECTOR" }

function RS_RishaImport:Build(moho, data, parent)
	local layer = moho:CreateNewLayer(MOHO[types[data.kind]], false)
	layer:SetName(data.name)
	if parent then moho:PlaceLayerInGroup(layer, parent, true, false) end
	moho:SetSelLayer(layer, false, false)
	if data.kind == "bone" then self:BuildBones(moho, layer, data) end
	if data.kind == "mesh" then self:BuildMesh(moho, layer, data) end
	if data.kind == "group" or data.kind == "bone" then
		if data.groupMask and data.groupMask > 0 then moho:LayerAsGroup(layer):SetGroupMask(data.groupMask) end
	end
	for _, child in ipairs(data.layers) do self:Build(moho, child, layer) end
	if data.kind == "switch" then
		local values = moho:LayerAsSwitch(layer):SwitchValues()
		for _, k in ipairs(data.switch) do values:SetValue(k[1], k[2]) end
	end
	if data.masking and data.masking > 0 then layer:SetMaskingMode(data.masking) end
	for _, k in ipairs(data.alpha) do layer.fAlpha:SetValue(k[1], k[2]) end
	layer:SetVisible(data.visible)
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
	moho:SetCurFrame(0)
	moho.document:SetShape(data.width, data.height)
	moho.document:SetStartFrame(1)
	moho.document:SetFps(data.fps)
	moho.document:SetEndFrame(data.frames)
	for _, l in ipairs(data.layers) do self:Build(moho, l, nil) end
	moho:UpdateUI()
	LM.GUI.Alert(LM.GUI.ALERT_INFO, "Risha Import", "Done. Save the project as .moho", nil, "OK")
end
